#!/usr/bin/env python3
"""Craft the Create Reborn shaft recipe in a real crafting table.

Called by tools/e2e.sh with the open game's control socket and the table's
coordinates. The slice-1 probe that blocked recipes on craft-menu clicks was
a falling-player artefact (the menu closes while the player falls through an
unloaded floor); with the player grounded, interact + click-slot work.

Asserts: three `minecraft:iron_ingot` in a vertical column -> one
`create_reborn:shaft` in the result slot (200), and the crafted shaft
reaches the inventory with the iron consumed.
"""
import json
import subprocess
import sys

SHAFT = "create_reborn:shaft"
COLUMN = [100, 103, 106]
# Slice 17: the SELFTEST inversion moved to tools/e2e.sh (the driven hand-crank
# shaft after its first use); every value here is asserted for real in both
# modes.


def main():
    # Line-buffered so a killed process still leaves its last lines in the
    # hosted log (a piped stdout is block-buffered by default).
    sys.stdout.reconfigure(line_buffering=True)
    sys.stderr.reconfigure(line_buffering=True)
    sock, ctl, x, y, z = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5]

    def run(*args):
        out = subprocess.run([ctl, "--socket", sock, *args], text=True, capture_output=True)
        try:
            return json.loads(out.stdout)
        except json.JSONDecodeError:
            raise SystemExit(f"ctl {' '.join(args)}: {out.stdout}{out.stderr}")

    def wait(ticks=4):
        run("wait", str(ticks))

    def open_table(tries=5):
        """Open the crafting table, retrying: the interact can race the
        server's block placement, lose the menu under load, or face a table
        that is not where we aim. The pin can also drop blocks when a chunk is
        not resident (recorded slice 1/14: the player fell through a missing
        floor and the menu never opened), so the floor under the table and the
        player is re-placed with it until the table reads back."""
        for attempt in range(tries):
            try:
                run("close")
            except SystemExit:
                pass
            placed = False
            for _ in range(3):
                for fx, fz in (
                    (x, z),
                    (str(int(x) - 1), z),
                    (x, str(int(z) + 1)),
                    (str(int(x) - 1), str(int(z) + 1)),
                ):
                    run("setblock", fx, str(int(y) - 1), fz, "minecraft:stone")
                run("setblock", x, y, z, "minecraft:crafting_table")
                wait(5)
                if run("block", x, y, z).get("block") == "minecraft:crafting_table":
                    placed = True
                    break
                wait(10)
            run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
            wait(3)
            reply = run("interact", x, y, z)
            wait(5)
            screen = run("screen")
            if "slots" in screen:
                return
            print(
                f"menu did not open (attempt {attempt + 1}/{tries}): table_back={placed} "
                f"interact={reply} block={run('block', x, y, z)} state={run('state')} screen={str(screen)[:300]}",
                flush=True,
            )
            wait(20)
        raise SystemExit(f"no menu is open after {tries} interact attempts")

    def slots():
        # The menu can be lost right after it opens (observed hosted: the
        # interact is accepted, then the next screen read says "playing").
        # Re-open on demand instead of dying on a transient.
        screen = {}
        for _ in range(3):
            screen = run("screen")
            if "slots" in screen:
                return screen["slots"]
            open_table()
        raise SystemExit(f"no menu is open: {screen}")

    def find(item, tries=5):
        for attempt in range(tries):
            for slot in slots():
                if slot.get("item") == item:
                    return slot["slot"]
            print(f"missing {item}, retrying ({attempt + 1}/{tries})", flush=True)
            wait(10)
        raise SystemExit(f"missing ingredient {item} in the menu/inventory")

    def result(tries=10):
        # The result slot is recomputed by the menu's server side; under a cold
        # or loaded hosted runner a 2-tick wait can still read it empty
        # (observed hosted, run 50225763095, first shaft recipe). Give it a
        # bounded window; a genuinely unmatched grid still ends None.
        for _ in range(tries):
            stack = [s for s in slots() if s["slot"] == 200]
            if stack and stack[0].get("item"):
                return stack[0]
            wait(5)
        return None

    try:
        run("close")
    except SystemExit:
        pass
    wait(5)
    run("setblock", x, y, z, "minecraft:air")
    run("setblock", x, y, z, "minecraft:crafting_table")
    wait(2)
    run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
    wait(3)
    run("command", "clear @s")
    run("give", "minecraft:iron_ingot", "3")
    wait(3)
    open_table()

    src = find("minecraft:iron_ingot")
    run("click-slot", str(src))
    wait(1)
    for target in COLUMN:
        run("click-slot", str(target), "right")
        wait(1)
    run("click-slot", str(src))
    wait(2)

    got = result()
    print("3 iron_ingot column ->", json.dumps(got))
    if not got or got.get("item") != SHAFT or got.get("count") != 1:
        print(f"FAIL: expected 1 {SHAFT} in result slot, got {got}", file=sys.stderr)
        raise SystemExit(1)

    run("click-slot", "200")
    wait(5)
    run("click-slot", "9")
    wait(3)
    counts = run("inventory")["counts"]
    made = counts.get(SHAFT, 0)
    iron = counts.get("minecraft:iron_ingot", 0)
    print(f"after take: shaft={made} iron_ingot={iron}")
    run("close")
    wait(3)
    if made != 1 or iron != 0:
        print(f"FAIL: crafted shaft in inventory={made} (want 1), iron left={iron} (want 0)", file=sys.stderr)
        raise SystemExit(1)
    print("recipe PASS: 3 iron_ingot -> 1 shaft, iron consumed")

    # Case 2: water wheel = 8 oak_planks ring + 1 shaft centre -> 1 water_wheel
    # (upstream recipe uses the minecraft:planks tag; oak_planks is the
    # recorded item substitute, proven here).
    try:
        run("close")
    except SystemExit:
        pass
    wait(5)
    run("setblock", x, y, z, "minecraft:air")
    run("setblock", x, y, z, "minecraft:crafting_table")
    wait(2)
    run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
    wait(3)
    run("command", "clear @s")
    run("give", "minecraft:oak_planks", "8")
    run("give", "create_reborn:shaft", "1")
    wait(3)
    open_table()
    src = find("minecraft:oak_planks")
    run("click-slot", str(src))
    wait(1)
    for target in [100, 101, 102, 103, 105, 106, 107, 108]:
        run("click-slot", str(target), "right")
        wait(1)
    run("click-slot", str(src))
    wait(2)
    src = find("create_reborn:shaft")
    run("click-slot", str(src))
    wait(1)
    run("click-slot", "104")
    wait(2)
    got = result()
    print("8 oak_planks ring + shaft ->", json.dumps(got))
    if not got or got.get("item") != "create_reborn:water_wheel" or got.get("count") != 1:
        print(f"FAIL: expected 1 create_reborn:water_wheel in result slot, got {got}", file=sys.stderr)
        raise SystemExit(1)
    run("click-slot", "200")
    wait(5)
    run("click-slot", "9")
    wait(3)
    counts = run("inventory")["counts"]
    wheel = counts.get("create_reborn:water_wheel", 0)
    planks = counts.get("minecraft:oak_planks", 0)
    shaft_left = counts.get("create_reborn:shaft", 0)
    print(f"after take: water_wheel={wheel} oak_planks={planks} shaft={shaft_left}")
    if wheel != 1 or planks != 0 or shaft_left != 0:
        print(
            f"FAIL: crafted water_wheel={wheel} (want 1), planks left={planks} (want 0), "
            f"shaft left={shaft_left} (want 0)",
            file=sys.stderr,
        )
        raise SystemExit(1)
    print("recipe PASS: 8 oak_planks + shaft -> 1 water_wheel, ingredients consumed")

    # Case 2b (slice 13): large water wheel = 8 oak_planks ring + 1 water_wheel
    # centre (upstream: minecraft:planks tag around a water_wheel).
    try:
        run("close")
    except SystemExit:
        pass
    wait(5)
    run("setblock", x, y, z, "minecraft:air")
    run("setblock", x, y, z, "minecraft:crafting_table")
    wait(2)
    run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
    wait(3)
    run("command", "clear @s")
    run("give", "minecraft:oak_planks", "8")
    run("give", "create_reborn:water_wheel", "1")
    wait(3)
    open_table()
    src = find("minecraft:oak_planks")
    run("click-slot", str(src))
    wait(1)
    for target in [100, 101, 102, 103, 105, 106, 107, 108]:
        run("click-slot", str(target), "right")
        wait(1)
    run("click-slot", str(src))
    wait(2)
    src = find("create_reborn:water_wheel")
    run("click-slot", str(src))
    wait(1)
    run("click-slot", "104")
    wait(2)
    got = result()
    print("8 oak_planks ring + water_wheel ->", json.dumps(got))
    if not got or got.get("item") != "create_reborn:large_water_wheel" or got.get("count") != 1:
        print(f"FAIL: expected 1 create_reborn:large_water_wheel in result slot, got {got}", file=sys.stderr)
        raise SystemExit(1)
    run("click-slot", "200")
    wait(5)
    run("click-slot", "9")
    wait(3)
    counts = run("inventory")["counts"]
    made = counts.get("create_reborn:large_water_wheel", 0)
    planks = counts.get("minecraft:oak_planks", 0)
    wheel_left = counts.get("create_reborn:water_wheel", 0)
    print(f"after take: large_water_wheel={made} oak_planks={planks} water_wheel={wheel_left}")
    if made != 1 or planks != 0 or wheel_left != 0:
        print(
            f"FAIL: crafted large_water_wheel={made} (want 1), planks left={planks} (want 0), "
            f"water_wheel left={wheel_left} (want 0)",
            file=sys.stderr,
        )
        raise SystemExit(1)
    print("recipe PASS: 8 oak_planks + water_wheel -> 1 large_water_wheel, ingredients consumed")

    def shapeless_case(label, gives, placements, want_id, take_slot="9", expected_id=None):
        try:
            run("close")
        except SystemExit:
            pass
        wait(5)
        run("setblock", x, y, z, "minecraft:air")
        run("setblock", x, y, z, "minecraft:crafting_table")
        wait(2)
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        run("command", "clear @s")
        for item, count in gives:
            run("give", item, str(count))
        wait(3)
        open_table()
        for item, mode, targets in placements:
            src = find(item)
            run("click-slot", str(src))
            wait(1)
            for target in targets:
                if mode == "right":
                    run("click-slot", str(target), "right")
                else:
                    run("click-slot", str(target))
                wait(1)
            if mode == "right":
                run("click-slot", str(src))
                wait(2)
        got = result()
        print(f"{label} ->", json.dumps(got))
        expect = expected_id or want_id
        if not got or got.get("item") != expect or got.get("count") != 1:
            marker = "(selftest, must fail) " if expect != want_id else ""
            print(f"FAIL: {marker}{label}: expected 1 {expect}, got {got}", file=sys.stderr)
            raise SystemExit(1)
        run("click-slot", "200")
        wait(5)
        run("click-slot", take_slot)
        wait(3)
        counts = run("inventory")["counts"]
        print(f"{label} after take:", json.dumps(counts))
        if counts.get(want_id, 0) != 1:
            print(f"FAIL: {label}: {want_id} in inventory={counts.get(want_id, 0)}, want 1", file=sys.stderr)
            raise SystemExit(1)
        for item, _count in gives:
            if counts.get(item, 0) != 0:
                print(f"FAIL: {label}: {item} left={counts.get(item, 0)}, want 0 (consumed)", file=sys.stderr)
                raise SystemExit(1)
        print(f"recipe PASS: {label}")

    shapeless_case(
        "shaft + oak_planks -> cogwheel",
        [("create_reborn:shaft", 1), ("minecraft:oak_planks", 1)],
        [("create_reborn:shaft", "left", ["100"]), ("minecraft:oak_planks", "right", ["101"])],
        "create_reborn:cogwheel",
    )
    shapeless_case(
        "andesite_casing + 3 iron_nugget -> encased_chain_drive",
        [("create_reborn:andesite_casing", 1), ("minecraft:iron_nugget", 3)],
        [("create_reborn:andesite_casing", "left", ["100"]), ("minecraft:iron_nugget", "right", ["101", "102", "103"])],
        "create_reborn:encased_chain_drive",
    )
    shapeless_case(
        "shaft + 2 oak_planks -> large_cogwheel",
        [("create_reborn:shaft", 1), ("minecraft:oak_planks", 2)],
        [("create_reborn:shaft", "left", ["100"]), ("minecraft:oak_planks", "right", ["101", "102"])],
        "create_reborn:large_cogwheel",
    )

    # Case 5: andesite alloy, upstream shaped BA/AB (A=andesite, B=iron nuggets;
    # the jar's c:nuggets/iron tag is substituted with the vanilla item).
    try:
        run("close")
    except SystemExit:
        pass
    wait(5)
    run("setblock", x, y, z, "minecraft:air")
    run("setblock", x, y, z, "minecraft:crafting_table")
    wait(2)
    run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
    wait(3)
    run("command", "clear @s")
    run("give", "minecraft:andesite", "2")
    run("give", "minecraft:iron_nugget", "2")
    wait(3)
    open_table()
    src = find("minecraft:iron_nugget")
    run("click-slot", str(src))
    wait(1)
    for target in ["100", "104"]:
        run("click-slot", str(target), "right")
        wait(1)
    run("click-slot", str(src))
    wait(2)
    src = find("minecraft:andesite")
    run("click-slot", str(src))
    wait(1)
    for target in ["101", "103"]:
        run("click-slot", str(target), "right")
        wait(1)
    run("click-slot", str(src))
    wait(2)
    got = result()
    print("iron_nugget x2 + andesite x2 diagonal ->", json.dumps(got))
    if not got or got.get("item") != "create_reborn:andesite_alloy" or got.get("count") != 1:
        print(f"FAIL: expected 1 create_reborn:andesite_alloy, got {got}", file=sys.stderr)
        raise SystemExit(1)
    run("click-slot", "200")
    wait(5)
    run("click-slot", "9")
    wait(3)
    counts = run("inventory")["counts"]
    print("after take:", json.dumps(counts))
    if counts.get("create_reborn:andesite_alloy", 0) != 1 or counts.get("minecraft:andesite", 0) != 0 or counts.get("minecraft:iron_nugget", 0) != 0:
        print(f"FAIL: alloy counts wrong: {counts}", file=sys.stderr)
        raise SystemExit(1)
    print("recipe PASS: andesite + iron_nuggets -> andesite_alloy, consumed")

    # Case 6 (slice 12): electron_tube, upstream shaped L/N (polished_rose_quartz
    # over c:plates/iron) -> our substitute glass over iron_ingot (neither
    # upstream ingredient is landed).
    try:
        run("close")
    except SystemExit:
        pass
    wait(5)
    run("setblock", x, y, z, "minecraft:air")
    run("setblock", x, y, z, "minecraft:crafting_table")
    wait(2)
    run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
    wait(3)
    run("command", "clear @s")
    run("give", "minecraft:glass", "1")
    run("give", "minecraft:iron_ingot", "1")
    wait(3)
    open_table()
    src = find("minecraft:glass")
    run("click-slot", str(src))
    wait(1)
    run("click-slot", "100", "right")
    wait(1)
    run("click-slot", str(src))
    wait(2)
    src = find("minecraft:iron_ingot")
    run("click-slot", str(src))
    wait(1)
    run("click-slot", "103", "right")
    wait(1)
    run("click-slot", str(src))
    wait(2)
    got = result()
    print("glass over iron_ingot ->", json.dumps(got))
    if not got or got.get("item") != "create_reborn:electron_tube" or got.get("count") != 1:
        print(f"FAIL: expected 1 create_reborn:electron_tube, got {got}", file=sys.stderr)
        raise SystemExit(1)
    run("click-slot", "200")
    wait(5)
    run("click-slot", "9")
    wait(3)
    counts = run("inventory")["counts"]
    print("after take:", json.dumps(counts))
    if counts.get("create_reborn:electron_tube", 0) != 1 or counts.get("minecraft:glass", 0) != 0 or counts.get("minecraft:iron_ingot", 0) != 0:
        print(f"FAIL: electron tube counts wrong: {counts}", file=sys.stderr)
        raise SystemExit(1)
    print("recipe PASS: glass + iron_ingot -> electron_tube, consumed")

    # Case 7 (slice 14): speedometer, upstream shaped C/A (compass over andesite
    # casing; the jar's casing id maps to our landed create_reborn:andesite_casing).
    try:
        run("close")
    except SystemExit:
        pass
    wait(5)
    run("setblock", x, y, z, "minecraft:air")
    run("setblock", x, y, z, "minecraft:crafting_table")
    wait(2)
    run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
    wait(3)
    run("command", "clear @s")
    run("give", "minecraft:compass", "1")
    run("give", "create_reborn:andesite_casing", "1")
    wait(3)
    open_table()
    src = find("minecraft:compass")
    run("click-slot", str(src))
    wait(1)
    run("click-slot", "100", "right")
    wait(1)
    run("click-slot", str(src))
    wait(2)
    src = find("create_reborn:andesite_casing")
    run("click-slot", str(src))
    wait(1)
    run("click-slot", "103", "right")
    wait(1)
    run("click-slot", str(src))
    wait(2)
    got = result()
    print("compass over andesite_casing ->", json.dumps(got))
    if not got or got.get("item") != "create_reborn:speedometer" or got.get("count") != 1:
        print(f"FAIL: expected 1 create_reborn:speedometer, got {got}", file=sys.stderr)
        raise SystemExit(1)
    run("click-slot", "200")
    wait(5)
    run("click-slot", "9")
    wait(3)
    counts = run("inventory")["counts"]
    print("after take:", json.dumps(counts))
    if (counts.get("create_reborn:speedometer", 0) != 1
            or counts.get("minecraft:compass", 0) != 0
            or counts.get("create_reborn:andesite_casing", 0) != 0):
        print(f"FAIL: speedometer counts wrong: {counts}", file=sys.stderr)
        raise SystemExit(1)
    print("recipe PASS: compass + andesite_casing -> speedometer, consumed")

    shapeless_case(
        "speedometer -> stressometer (conversion)",
        [("create_reborn:speedometer", 1)],
        [("create_reborn:speedometer", "left", ["100"])],
        "create_reborn:stressometer",
    )
    shapeless_case(
        "stressometer -> speedometer (conversion)",
        [("create_reborn:stressometer", 1)],
        [("create_reborn:stressometer", "left", ["100"])],
        "create_reborn:speedometer",
    )

    shapeless_case(
        "encased_chain_drive + electron_tube -> adjustable_chain_gearshift",
        [("create_reborn:encased_chain_drive", 1), ("create_reborn:electron_tube", 1)],
        [("create_reborn:encased_chain_drive", "left", ["100"]), ("create_reborn:electron_tube", "right", ["101"])],
        "create_reborn:adjustable_chain_gearshift",
    )
    # Last, so the crafted item stays in the hotbar for the e2e placement leg
    # (take the result into hotbar slot 0, not the main inventory).
    shapeless_case(
        "brass_casing + cogwheel + electron_tube -> sequenced_gearshift",
        [("create_reborn:brass_casing", 1), ("create_reborn:cogwheel", 1), ("create_reborn:electron_tube", 1)],
        [("create_reborn:brass_casing", "left", ["100"]), ("create_reborn:cogwheel", "right", ["101"]), ("create_reborn:electron_tube", "right", ["102"])],
        "create_reborn:sequenced_gearshift",
        take_slot="0",
    )

    def crafted_transforms_case():
        """The clutch/gearshift/gearbox recipes in one table session.

        Jar recipes, re-derived from create-1.21.1-6.0.10.jar:
          clutch    shapeless andesite_casing + shaft + c:dusts/redstone
          gearshift shapeless andesite_casing + cogwheel + c:dusts/redstone
          gearbox   shaped " C ", "CBC", " C " (B casing, C cogwheel)
        c:dusts/redstone is substituted with minecraft:redstone (this port
        declares no tags). Each output goes to an empty hotbar slot so
        tools/e2e.sh can place the exact crafted block on a motor line and
        re-assert its transform. Slice 16 crafts the vertical_gearbox
        item (shaped "C C"," B ","C C") and its two conversion recipes
        (shapeless gearbox <-> vertical_gearbox). Slice 17 crafts the hand
        crank (shaped "CCC","  A": 3 planks + andesite alloy, the jar's
        planks tag substituted with oak_planks) for tools/e2e.sh to place
        and turn.
        """

        def place(item, targets):
            src = find(item)
            run("click-slot", str(src))
            wait(1)
            for target in targets:
                run("click-slot", str(target), "right")
                wait(1)
            run("click-slot", str(src))
            wait(2)

        def empty_hotbar_slot():
            for slot in slots():
                if slot["slot"] < 9 and not slot.get("item"):
                    return slot["slot"]
            raise SystemExit("no empty hotbar slot for the crafted result")

        def take(want_id, label, ingredients=(), replace=None):
            got = result()
            if not got and replace:
                grid = [s for s in slots() if 100 <= s["slot"] <= 108]
                print(f"{label}: null result, grid={json.dumps(grid)}; re-placing and retrying once", flush=True)
                replace()
                got = result()
            print(f"{label} ->", json.dumps(got))
            if not got or got.get("item") != want_id or got.get("count") != 1:
                grid = [s for s in slots() if 100 <= s["slot"] <= 108]
                print(f"{label}: crafting grid at failure: {json.dumps(grid)}", flush=True)
                print(f"FAIL: {label}: expected 1 {want_id}, got {got}", file=sys.stderr)
                raise SystemExit(1)
            run("click-slot", "200")
            wait(5)
            # The item rides the cursor until a hotbar click lands it. That
            # click can race (recorded slice 21: the crafted result was gone
            # from the inventory afterwards, i.e. still on the cursor), so
            # retry while it is absent; a present item breaks out at once.
            for _ in range(3):
                target = empty_hotbar_slot()
                print(f"{label}: taking into hotbar slot {target}")
                run("click-slot", str(target))
                wait(3)
                counts = run("inventory")["counts"]
                if counts.get(want_id, 0) != 0:
                    break
                print(f"{label}: {want_id} not in the inventory after the take; retrying", flush=True)
            print(f"{label} after take:", json.dumps(counts))
            if counts.get(want_id, 0) != 1:
                print(f"FAIL: {label}: {want_id} in inventory={counts.get(want_id, 0)}, want 1", file=sys.stderr)
                raise SystemExit(1)
            for ing in ingredients:
                if counts.get(ing, 0) != 0:
                    print(f"FAIL: {label}: {ing} left={counts.get(ing, 0)}, want 0 (consumed)", file=sys.stderr)
                    raise SystemExit(1)

        try:
            run("close")
        except SystemExit:
            pass
        wait(5)
        run("setblock", x, y, z, "minecraft:air")
        run("setblock", x, y, z, "minecraft:crafting_table")
        wait(2)
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        # No `clear @s` here: the sequenced gearshift crafted just before this
        # case sits in hotbar slot 0 and tools/e2e.sh places it right after
        # craft_check. Earlier cases consume every ingredient they give, so
        # the inventory holds only their crafted outputs.
        run("give", "create_reborn:andesite_casing", "3")
        run("give", "create_reborn:shaft", "1")
        run("give", "create_reborn:cogwheel", "5")
        run("give", "minecraft:redstone", "2")
        wait(3)
        open_table()

        place("create_reborn:andesite_casing", ["100"])
        place("create_reborn:shaft", ["101"])
        place("minecraft:redstone", ["102"])
        take("create_reborn:clutch", "casing + shaft + redstone -> clutch")

        place("create_reborn:andesite_casing", ["100"])
        place("create_reborn:cogwheel", ["101"])
        place("minecraft:redstone", ["102"])
        take("create_reborn:gearshift", "casing + cogwheel + redstone -> gearshift")

        place("create_reborn:cogwheel", ["101", "103", "105", "107"])
        place("create_reborn:andesite_casing", ["104"])
        take("create_reborn:gearbox", "4 cogwheel around casing -> gearbox")

        # Slice 16: vertical_gearbox item + conversions. The gearbox crafted
        # above converts to the vertical_gearbox item and back; the item has
        # no block in this port, so only the result slot and consumption are
        # asserted.
        place("create_reborn:gearbox", ["100"])
        take("create_reborn:vertical_gearbox", "gearbox -> vertical_gearbox (conversion)",
             ingredients=("create_reborn:gearbox",))

        place("create_reborn:vertical_gearbox", ["100"])
        take("create_reborn:gearbox", "vertical_gearbox -> gearbox (conversion)",
             ingredients=("create_reborn:vertical_gearbox",))

        run("give", "create_reborn:cogwheel", "4")
        run("give", "create_reborn:andesite_casing", "1")
        wait(3)
        place("create_reborn:cogwheel", ["100", "102", "106", "108"])
        place("create_reborn:andesite_casing", ["104"])
        take("create_reborn:vertical_gearbox", "4 cogwheel + casing -> vertical_gearbox",
             ingredients=("create_reborn:cogwheel", "create_reborn:andesite_casing"))

        # Slice 17: hand crank, the jar's shaped "CCC","  A" (C = #minecraft:planks,
        # A = create:andesite_alloy) with our oak_planks substitute and landed
        # alloy. The crafted block stays in a hotbar slot for tools/e2e.sh to
        # place and turn.
        run("give", "minecraft:oak_planks", "3")
        run("give", "create_reborn:andesite_alloy", "1")
        wait(3)
        place("minecraft:oak_planks", ["100", "101", "102"])
        place("create_reborn:andesite_alloy", ["105"])
        take("create_reborn:hand_crank", "3 oak_planks + andesite_alloy -> hand_crank",
             ingredients=("minecraft:oak_planks", "create_reborn:andesite_alloy"))

        # Slice 20: the millstone, the jar's shaped "C"/"S"/"I" (cogwheel /
        # andesite_casing / tag c:stones, our stone substitute).
        run("give", "create_reborn:cogwheel", "1")
        run("give", "create_reborn:andesite_casing", "1")
        run("give", "minecraft:stone", "1")
        wait(3)
        place("create_reborn:cogwheel", ["100"])
        place("create_reborn:andesite_casing", ["103"])
        place("minecraft:stone", ["106"])
        take("create_reborn:millstone", "cogwheel + casing + stone -> millstone",
             ingredients=("create_reborn:cogwheel", "create_reborn:andesite_casing", "minecraft:stone"))

        # Slice 21: the encased fan, the jar's shaped "S"/"A"/"P" (shaft /
        # andesite_casing / create:propeller) with our cogwheel substitute for
        # the unlanded propeller item.
        run("give", "create_reborn:shaft", "1")
        run("give", "create_reborn:andesite_casing", "1")
        run("give", "create_reborn:cogwheel", "1")
        wait(3)
        def fan_grid():
            place("create_reborn:shaft", ["100"])
            place("create_reborn:andesite_casing", ["103"])
            place("create_reborn:cogwheel", ["106"])

        fan_grid()
        take("create_reborn:encased_fan", "shaft + casing + cogwheel -> encased_fan",
             ingredients=("create_reborn:shaft", "create_reborn:andesite_casing", "create_reborn:cogwheel"),
             replace=fan_grid)

    crafted_transforms_case()


if __name__ == "__main__":
    main()
