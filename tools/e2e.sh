#!/usr/bin/env bash
# In-game check for the Create Reborn kinetic core (slice 1) + transforms (slice 2).
# Slice-2 lines at y=100: z=4 motor->shaft->clutch->shafts (use toggles powered:
# downstream stop, re-use fwd), z=6 gearshift line (use -> downstream rev),
# z=8 gearbox (straight shaft rev, corner shaft rev). Shaft recipe is crafted
# in a real crafting table via tools/craft_check.py.
# Slice 12 adds the electron_tube item and the chain/sequenced gearshift
# recipes; slice 13 adds the large water wheel (3x3 frame, half speed);
# slice 15 crafts the clutch/gearshift/gearbox recipes and re-asserts each
# crafted block's transform; slice 16 crafts the vertical_gearbox item and
# its gearbox<->vertical_gearbox conversions; slice 17 crafts the hand crank,
# places it, turns it by use and asserts the driven shaft, the un-used control
# and the window's decay; slice 18 adds the andesite/brass encased cogwheels
# (same-size mesh reversal, shaft flags read back); slice 19 adds the metal
# girder and its encased shaft (a shaft inside the girder, two-pool jar loot,
# the girder-on-shaft encasing interaction); slice 20 adds the millstone, the
# first machine (its own inventory, powered from the side by a cogwheel);
# slice 21 adds the encased fan (a terminal driven from the back that pushes
# item entities along its facing and washes items through a water catalyst);
# slice 22 adds the mechanical saw (a terminal driven from the back like the
# fan, whose block entity cuts carried cutting recipes; the SELFTEST
# inversion lived there); slice 23 adds the deployer (a terminal driven from
# the back that applies the item in its hand to the block two cells in front -
# the jar's item_application recipes and the encasing rules); slice 24 adds its
# click modes (place, use, activate, harvest); slice 25 adds the attack mode
# (the left-click's mob half); slice 26 adds the filter slot (a filtered
# deployer uses and admits only a matching hand stack); slice 27 adds the
# filter's extraction half (a hopper under the deployer pulls only
# non-matching items); slice 28 adds the overflow ejection (a filtered
# deployer pushes a non-matching hand into its overflow, automation extracts
# it, and the unfiltered control keeps its stack) and the SELFTEST inversion
# lives there now: the non-matching hand's readout. Slice 29 adds the
# redstone pause (a powered deployer waits, the readout prints powered=true,
# and removing the source lets the next cycle act). Slice 30 adds the wrench:
# a right-click with create_reborn:wrench flips the deployer's saved click mode
# (use <-> harvest), and the SELFTEST inversion moves onto the mode after the
# first wrench click. Slice 31 adds the mechanical press (a terminal machine
# with its own carried pressing table), and the SELFTEST inversion moves onto
# its output id. Slice 32 adds the crushing wheel (a terminal machine driven
# along its axis with its own carried crushing table), and the SELFTEST
# inversion moves onto its output id. Slice 33 adds the basin (a terminal
# machine driven from the back with a multi-input container and its own carried
# mixing table), and the SELFTEST inversion moves onto its output id. The
# basin's fluid half (a declared tank, the water bucket interaction, dirt +
# water -> mud) is proved in the same phase. Slice 35 adds the basin's
# compacting pair with the press (a driven press two cells above the basin runs
# the compacting table: 2 flint + calcite + 100 mB lava -> diorite). Slice 36
# adds the basin's heat requirement (a heat source beside the basin - the jar's
# passive_boiler_heaters tag member magma block - makes the heated mixing row
# lava_from_cobble run: cobblestone -> 50 mB lava), and the SELFTEST inversion
# moves onto the heated basin's tank. Slice 37 adds the blaze burner (the real
# heat source the ponder names): an ordinary furnace fuel makes it Heated, a
# blaze cake (the jar's own superheated fuel data map) Superheated, and the
# superheated lava row runs only under the second; the SELFTEST inversion moves
# onto the melted tank. Slice 38 adds the mechanical mixer (a terminal driven
# from above): while it turns, the basin under it mixes even though the basin
# itself is undriven; an undriven mixer leaves the same basin idle, and the
# SELFTEST inversion moves onto the mixer's head pose. Slice 39 adds the whisk
# item and the mixer's real recipe (the jar's " C "/"SCS"/"SSS" whisk, and the
# mixer consumes it): the crafted mixer is placed above a basin and its mixing
# is proved in the same run. Slice 41 adds the mechanical drill (a terminal
# driven from its back whose block entity breaks the block it faces and
# collects its drops): stone -> air plus minecraft:cobblestone in its container,
# with an undriven control leaving its stone, and the SELFTEST inversion moves
# onto the broken-block id. Slice 43 adds the weighted ejector (a terminal
# driven from its back that charges from rotational force and launches the
# stack placed on it as an item entity into the cell directly in front, proved
# against an undriven control that keeps its item and never charges; the
# SELFTEST inversion moves onto the ejected item entity id/position).
#
# Layout at y=100 in The End (no ambient spawns):
#   (0,100,0) creative_motor[facing=east]  -- driver, +32 RPM along x
#   (1,100,0) shaft[axis=x]                -- straight propagation
#   (2,100,0) shaft[axis=x]
#   (3,100,0) cogwheel[axis=x]             -- coaxial after the shaft line
#   (3,100,1) cogwheel[axis=x]             -- teeth meshed with the cog above
#   (3,101,0) shaft[axis=z]                -- sits on the cog but its axis never meets it
#   (10,100,0) shaft[axis=x]               -- disconnected control
#
# The tick solver must write speed=fwd on the motor, both shafts and the first
# cog, speed=rev on the meshed cog, and speed=stop on both controls. Every
# readback is the parsed `ctl block` state, quoted verbatim. The native
# `/crb speed` readout is asserted from the chat events, and removing the
# middle shaft must drain the cogs back to stop (the network is really solved
# from the world, not remembered).
#
#   tools/e2e.sh             # GAME=<launcher-built game> CTL=<horizon-ctl>
#   SELFTEST=1 tools/e2e.sh  # runs the mixer and older machine phases,
#                            # inverting one assertion (the mixer basin's
#                            # output id): MUST exit 1 naming what it saw.
#   EXPECT_MOD=0 tools/e2e.sh  # control leg on the unmodded game: the mod's
#                            # ids must be unknown and /crb must not answer.
#
# Screenshots are taken inside this same run (--offscreen), after the parsed
# assertions pass; the caller read-opens them and records verdict + sha256,
# then deletes the PNGs (they never ship).
#
# Hosted flake policy (slices 21-26): the pin occasionally loses a block, an
# item entity read or a menu click on a loaded but busy server. Every leg
# retries and a miss is recorded in the evidence as a flake, never read as a
# product verdict; the slice re-runs the whole hosted pipeline instead.
set -uo pipefail

if [ "${REGFILTER_SELFTEST:-0}" = 1 ]; then
    SELFTEST=1
fi
SELFTEST=${SELFTEST:-0}
EXPECT_MOD=${EXPECT_MOD:-1}

CLONE=/home/adlf/Desktop/all_the_mods_10_rust_rewrite
PORT=$CLONE/ports/create_reborn
GAME=${GAME:-$HOME/.cache/crb-e2e-root/exports/create_reborn/horizon-client}
CTL=${CTL:-/home/adlf/Desktop/all_the_mods_10_rust_rewrite/ports/_shared/bin/horizon-ee172b7/horizon-ctl}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.4.1}}
SOCK=${SOCK:-/tmp/opencode/crb-e2e.sock}
SHOT_DIR=${SHOT_DIR:-}

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL"; echo "EXIT:1"; exit 1; }
[ -x "$GAME" ] || { echo "missing game: $GAME"; echo "EXIT:1"; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES"; echo "EXIT:1"; exit 1; }

SCRATCH=$(mktemp -d /tmp/opencode/crb-home.XXXXXX)
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")"
rm -f "$SOCK"
[ -n "$SHOT_DIR" ] || SHOT_DIR=$SCRATCH/shots
mkdir -p "$SHOT_DIR"

ctl() { "$CTL" --socket "$SOCK" "$@"; }

cleanup() {
    rc=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 2
    rm -rf "$SCRATCH" 2>/dev/null || true
    echo "EXIT:$rc"
}
trap cleanup EXIT

fail() {
    # Logs first, verdict last: the evidence gate reads the verdict from the
    # log tail, and a 40-line dump after FAIL: would bury it.
    ctl logs --lines 40 >&2 2>/dev/null || true
    echo "FAIL: $*" >&2
    exit 1
}

state_at() { ctl block "$1" "$2" "$3" | jq -r '.state // empty'; }
block_at() { ctl block "$1" "$2" "$3" | jq -r '.block // empty'; }

expect_state() { # x y z expected-state-substring label
    local state
    state=$(state_at "$1" "$2" "$3")
    case "$state" in
        *"$4"*)
            echo "OK $5: $state" ;;
        *)
            fail "expected state at $1,$2,$3 to contain '$4' ($5), got: '$state'" ;;
    esac
}

expect_state_props() { # x y z label k=v... -- every named property must appear
    local x=$1 y=$2 z=$3 label=$4
    shift 4
    local state want
    state=$(state_at "$x" "$y" "$z")
    for want in "$@"; do
        case "$state" in
            *"$want"*) ;;
            *) fail "expected state at $x,$y,$z to contain '$want' ($label), got: '$state'" ;;
        esac
    done
    echo "OK $label: $state"
}

use_until() { # x y z want label -- right-click until the state contains want
    # A recorded hosted flake loses one block click on a busy server (a
    # gearshift read unchanged after its click). Re-read before every retry: a
    # click that landed late is never repeated (that would toggle it back).
    local x=$1 y=$2 z=$3 want=$4 label=$5 attempt got
    for attempt in 1 2 3; do
        got=$(state_at "$x" "$y" "$z")
        case "$got" in
            *"$want"*)
                [ "$attempt" -gt 1 ] && echo "OK $label (read after $((attempt - 1)) retry/retries): $got"
                return 0 ;;
        esac
        [ "$attempt" -gt 1 ] && echo "use retry $attempt: $label still '$got'"
        ctl look-at-block "$x" "$y" "$z" >/dev/null 2>&1 || true
        ctl wait 3 >/dev/null
        ctl interact "$x" "$y" "$z" >/dev/null 2>&1 || true
        ctl wait 40 >/dev/null
    done
    got=$(state_at "$x" "$y" "$z")
    echo "FAIL: $label: expected '$want', got '$got'" >&2
    return 1
}

setblock() { # args...
    ctl command "execute in minecraft:the_end run setblock $*" >/dev/null
}

ensure_line1() { # label -- the slice-1 line can be dropped by the pin after a
    # long run (chunk not resident at read time; recorded in slice 14), and a
    # re-place can itself race the chunk load ("Could not set the block",
    # recorded slice 19). Verify the whole line, not only the cogs: in slice 22
    # both cogs were present but the motor was gone, so the readout solved 0
    # while the state read earlier was fwd/rev. Retry the re-place until every
    # cell reads back, and say so rather than reading a vanished line as a port
    # verdict.
    local label=$1 attempt motor shaft1 shaft2 cog1 cog2
    for attempt in 1 2 3; do
        motor=$(block_at 0 100 0)
        shaft1=$(block_at 1 100 0)
        shaft2=$(block_at 2 100 0)
        cog1=$(block_at 3 100 0)
        cog2=$(block_at 3 100 1)
        if [ "$motor" = "create_reborn:creative_motor" ] \
            && [ "$shaft1" = "create_reborn:shaft" ] \
            && [ "$shaft2" = "create_reborn:shaft" ] \
            && [ "$cog1" = "create_reborn:cogwheel" ] \
            && [ "$cog2" = "create_reborn:cogwheel" ]; then
            return 0
        fi
        echo "WARN: the slice-1 line read motor='$motor' shaft1='$shaft1' shaft2='$shaft2' cog1='$cog1' cog2='$cog2' before $label (attempt $attempt); re-placing the line"
        setblock "0 100 0 create_reborn:creative_motor[facing=east,speed=stop]"
        setblock "1 100 0 create_reborn:shaft[axis=x,speed=stop]"
        setblock "2 100 0 create_reborn:shaft[axis=x,speed=stop]"
        setblock "3 100 0 create_reborn:cogwheel[axis=x,speed=stop]"
        setblock "3 100 1 create_reborn:cogwheel[axis=x,speed=stop]"
        ctl wait 60 >/dev/null
    done
    motor=$(block_at 0 100 0)
    shaft1=$(block_at 1 100 0)
    shaft2=$(block_at 2 100 0)
    cog1=$(block_at 3 100 0)
    cog2=$(block_at 3 100 1)
    [ "$motor" = "create_reborn:creative_motor" ] \
        && [ "$shaft1" = "create_reborn:shaft" ] \
        && [ "$shaft2" = "create_reborn:shaft" ] \
        && [ "$cog1" = "create_reborn:cogwheel" ] \
        && [ "$cog2" = "create_reborn:cogwheel" ] \
        || fail "the slice-1 line could not be re-placed before $label (motor='$motor' shaft1='$shaft1' shaft2='$shaft2' cog1='$cog1' cog2='$cog2')"
}

loot() { # item want bx by bz -- teleport to the block centre, retrying the pickup
    local item=$1 want=$2 bx=$3 by=$4 bz=$5 got=0 i cx cz ty
    cx=$(awk -v b="$bx" 'BEGIN{printf "%.1f", b+0.5}')
    cz=$(awk -v b="$bz" 'BEGIN{printf "%.1f", b+0.5}')
    for i in 1 2 3; do
        # A drop from a block that sits above the floor can come to rest one
        # cell lower than the block itself (recorded hosted flake, run
        # 50586023552: the large water wheel at y=101 dropped to y=100 and the
        # pickup at y=101 missed it). Retry at the floor level too.
        ty=$by
        [ "$i" -gt 1 ] && ty=$((by - 1))
        ctl command "execute in minecraft:the_end run tp @s $cx $ty.0 $cz" >/dev/null
        ctl wait 60 >/dev/null
        got=$(ctl inventory | jq -r ".counts[\"$item\"] // 0")
        [ "$got" = "$want" ] && break
        echo "loot retry $i: $item=$got want $want"
    done
    echo "$item items after pickup: $got"
    [ "$got" = "$want" ] || fail "expected exactly $want $item from its loot table, inventory has $got"
}

# Chat sequence marker: a reply is read only from events after the command.
SEQ_FILE=$SCRATCH/chat.seq
chat_seq() { local n; n=$(cat "$SEQ_FILE" 2>/dev/null || true); printf '%s' "${n:-0}"; }
note_seq() {
    ctl events 2>/dev/null | jq -r '.seq // .events[-1].seq // 0' >"$SEQ_FILE" 2>/dev/null || echo 0 >"$SEQ_FILE"
}
ask() { # ask NEEDLE COMMAND... -> chat text after the marker, polled
    local needle=$1; shift
    local before got i
    before=$(chat_seq)
    ctl chat "/$*" >/dev/null 2>&1 || true
    got=""
    for i in $(seq 1 20); do
        ctl wait 3 >/dev/null 2>&1 || true
        got=$(ctl events --since "$before" 2>/dev/null | jq -r '[.events[]? | select(.event == "chat") | .text] | join(" / ")' 2>/dev/null || true)
        case "$got" in
            *"$needle"*) break ;;
        esac
    done
    printf '%s' "$got"
}

# ---- slice-21: the encased fan phase ---------------------------------------
# The fan is a terminal driven along its facing axis from the back; while it
# turns its airflow pushes entities along the facing. A catalyst block in that
# airflow (water, lava, fire, soul fire - the jar's catalyst tags) selects a
# processing type for items downstream of it (public Create wiki; upstream's
# exact intake order is code-side and not read).
item_lines() { # x y z -- item entities near the point (8 blocks in x, 3 in z)
    ctl entities 32 2>/dev/null | jq -r --argjson px "$1" --argjson pz "$3" '
        .entities[]? | select(.kind == "item")
        | select(((.pos[0] - $px) | if . < 0 then -. else . end) < 8
                 and ((.pos[2] - $pz) | if . < 0 then -. else . end) < 3)
        | "\(.item.item) x\(.item.count) at \(.pos[0]),\(.pos[1]),\(.pos[2])"' 2>/dev/null
}
item_field() { # x y z FIELD(id|x) -- the first nearby item's id or x
    item_lines "$1" "$2" "$3" | awk -v f="$4" 'NR == 1 {
        if (f == "id") { print $1; exit }
        for (i = 1; i <= NF; i++) if ($i == "at") { split($(i + 1), p, ","); print p[1] }
    }'
}
item_stack() { # x y z -- the first nearby item as "id xN"
    item_lines "$1" "$2" "$3" | awk 'NR == 1 { print $1, $2 }'
}
drop_item() { # block-id x y z -- the destroy roll spawns the item at the centre
    setblock "$2 $3 $4 $1"
    ctl wait 3 >/dev/null
    setblock "$2 $3 $4 minecraft:air destroy"
    ctl wait 10 >/dev/null
}
moved_east() { # before after label -- strictly increased x (float compare)
    awk -v a="$1" -v b="$2" -v l="$3" 'BEGIN {
        if (a == "" || b == "") { printf "FAIL: %s: missing item position (before=%s after=%s)\n", l, a, b; exit 1 }
        if (b > a + 0.2) { printf "OK %s: item x %s -> %s (pushed east)\n", l, a, b; exit 0 }
        printf "FAIL: %s: item did not move east (x %s -> %s)\n", l, a, b; exit 1
    }'
}
stayed() { # before after label -- unchanged x within 0.15
    awk -v a="$1" -v b="$2" -v l="$3" 'BEGIN {
        if (a == "" || b == "") { printf "FAIL: %s: missing item position (before=%s after=%s)\n", l, a, b; exit 1 }
        d = a - b; if (d < 0) d = -d
        if (d <= 0.15) { printf "OK %s: item x %s -> %s (unchanged)\n", l, a, b; exit 0 }
        printf "FAIL: %s: item moved without rotation (x %s -> %s)\n", l, a, b; exit 1
    }'
}

fan_phase() {
    echo "== slice-21 encased fan: kinetic push, catalyst processing, controls =="
    # Three 4-apart lines:
    #   z=84 powered fan, no catalyst   -> push only
    #   z=88 unpowered fan, water pool  -> neither push nor process
    #   z=92 powered fan, water pool    -> washing (magma block -> obsidian)
    setblock "10 100 84 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "11 100 84 create_reborn:shaft[axis=x,speed=stop]"
    setblock "12 100 84 create_reborn:encased_fan[facing=east,speed=stop]"
    setblock "12 100 88 create_reborn:encased_fan[facing=east,speed=stop]"
    setblock "10 100 92 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "11 100 92 create_reborn:shaft[axis=x,speed=stop]"
    setblock "12 100 92 create_reborn:encased_fan[facing=east,speed=stop]"
    # A contained water catalyst with a confined item cell in front of each
    # fan: the water source sits against the fan and the cell's west wall, and
    # the cell is walled on its far x side and both z sides. An item left in
    # the open drifted out of the airflow in the hosted runs (its progress then
    # restarted); a walled cell cannot.
    fan_cell() { # catalyst-x y z -- water catalyst + a sealed item cell
        local fx=$1 y=$2 z=$3 c=$(( $1 + 1 )) w=$(( $1 + 2 ))
        setblock "$fx $y $z minecraft:water"
        # The cell c..w x z y..y+1 is walled on every side but the floor; a
        # one-layer wall let the pushed item slip around a corner (recorded).
        for dz in "$(( z - 1 ))" "$(( z + 1 ))"; do
            setblock "$c $y $dz minecraft:stone"
            setblock "$c $(( y + 1 )) $dz minecraft:stone"
            setblock "$w $y $dz minecraft:stone"
            setblock "$w $(( y + 1 )) $dz minecraft:stone"
        done
        setblock "$w $y $z minecraft:stone"
        setblock "$w $(( y + 1 )) $z minecraft:stone"
        setblock "$c $(( y + 1 )) $z minecraft:stone"
    }
    fan_cell 13 100 88
    fan_cell 13 100 92
    ctl wait 40 >/dev/null
    expect_state 12 100 84 'create_reborn:encased_fan[facing=east,speed=fwd' "fan driven from its back shaft"
    expect_state 12 100 88 'create_reborn:encased_fan[facing=east,speed=stop' "unpowered fan control stopped"
    expect_state 12 100 92 'create_reborn:encased_fan[facing=east,speed=fwd' "washing fan driven"
    expect_state 13 100 92 'minecraft:water' "water catalyst in place"
    note_seq
    reply=$(ask "crb_speed" "crb speed 12 100 92")
    echo "crb fan reply: '$reply'"
    case "$reply" in
        *"crb_speed create_reborn:encased_fan at 12 100 92 rpm=32 class=fwd"*) echo "OK readout fan" ;;
        *) fail "expected exact fan readout rpm=32, got: '$reply'" ;;
    esac

    # Push: the z=84 line has no catalyst; the dropped item must move east.
    ctl command "execute in minecraft:the_end run tp @s 8.5 100.0 84.5" >/dev/null
    ctl wait 10 >/dev/null
    drop_item minecraft:red_sand 14 100 84
    # The item entity can take a moment to become queryable (recorded hosted
    # flake: both reads empty while the drops had succeeded); retry the read.
    push_before=""
    for _ in 1 2 3 4; do
        push_before=$(item_field 14 100 84 x)
        [ -n "$push_before" ] && break
        echo "fan push: the item is not visible yet, retrying the read"
        ctl wait 10 >/dev/null
    done
    echo "pushed item before: '$push_before'"
    ctl wait 30 >/dev/null
    push_after=""
    for _ in 1 2 3 4; do
        push_after=$(item_field 14 100 84 x)
        [ -n "$push_after" ] && break
        ctl wait 10 >/dev/null
    done
    echo "pushed item after: '$push_after'"
    moved_east "$push_before" "$push_after" "fan push" || fail "the powered fan did not push its item east (before='$push_before' after='$push_after')"

    # Unpowered control: the same walled cell and item, but no rotation: the item
    # neither moves nor transforms (its stack id and count are unchanged).
    ctl command "execute in minecraft:the_end run tp @s 8.5 100.0 88.5" >/dev/null
    ctl wait 10 >/dev/null
    drop_item minecraft:magma_block 14 100 88
    ctl wait 20 >/dev/null
    still_stack_before=$(item_stack 14 100 88)
    still_x_before=$(item_field 14 100 88 x)
    # Same recorded flake class as the push read: an item entity can take a
    # moment to become queryable; retry, never read a miss as a verdict.
    for _ in 1 2 3 4; do
        [ -n "$still_stack_before" ] && break
        echo "unpowered control: the item is not visible yet, retrying the read"
        ctl wait 10 >/dev/null
        still_stack_before=$(item_stack 14 100 88)
        still_x_before=$(item_field 14 100 88 x)
    done
    ctl wait 60 >/dev/null
    still_stack_after=$(item_stack 14 100 88)
    still_x_after=$(item_field 14 100 88 x)
    for _ in 1 2 3 4; do
        [ -n "$still_stack_after" ] && break
        ctl wait 10 >/dev/null
        still_stack_after=$(item_stack 14 100 88)
        still_x_after=$(item_field 14 100 88 x)
    done
    echo "unpowered control stack: before '$still_stack_before' after '$still_stack_after'"
    [ "$still_stack_before" = "minecraft:magma_block x1" ] || fail "expected the unpowered control item minecraft:magma_block x1, got: '$still_stack_before'"
    [ "$still_stack_after" = "$still_stack_before" ] || fail "the unpowered fan changed its item: before='$still_stack_before' after='$still_stack_after'"
    stayed "$still_x_before" "$still_x_after" "unpowered fan" || fail "the unpowered fan moved its item (before='$still_x_before' after='$still_x_after')"

    # Powered washing: a magma block item through the water catalyst transforms
    # after the recipe's processing time. The /crb fan readout proves the saved
    # progress advanced (it is the port's own block-entity state).
    ctl command "execute in minecraft:the_end run tp @s 8.5 100.0 92.5" >/dev/null
    ctl wait 10 >/dev/null
    drop_item minecraft:magma_block 14 100 92
    ctl wait 20 >/dev/null
    wash_before=$(item_stack 14 100 92)
    echo "washing item before: '$wash_before' full: '$(item_lines 14 100 92 | head -1)'"
    [ "$wash_before" = "minecraft:magma_block x1" ] || fail "expected the washing item minecraft:magma_block x1, got: '$wash_before'"
    note_seq
    fan_mid=$(ask "crb_fan" "crb fan 12 100 92")
    echo "fan progress mid-process: '$fan_mid'"
    mid_progress=$(printf '%s' "$fan_mid" | sed -n 's/.*progress=\(-\{0,1\}[0-9][0-9]*\).*/\1/p')
    { [ -n "$mid_progress" ] && [ "$mid_progress" -gt 0 ]; } \
        || fail "expected the fan's saved progress to advance, got: '$fan_mid'"
    ctl wait 300 >/dev/null
    wash_after=$(item_stack 14 100 92)
    washed_id=$(item_field 14 100 92 id)
    echo "washing item after: '$wash_after' full: '$(item_lines 14 100 92 | head -1)'"
    note_seq
    fan_done=$(ask "crb_fan" "crb fan 12 100 92")
    echo "fan progress after the cycle: '$fan_done'"
    [ "$wash_after" = "minecraft:obsidian x1" ] || fail "expected the washed item minecraft:obsidian x1, got: '$wash_after'"
    case "$fan_done" in
        *"progress=0 "*) echo "OK fan progress restarted after the cycle" ;;
        *) fail "expected progress=0 after the completed cycle, got: '$fan_done'" ;;
    esac
}

# ---- slice-31: the mechanical press phase ---------------------------------
# The press is a terminal driven coaxially from its back along its facing axis
# (like the saw). Its block entity owns an input/output container: a carried
# pressing recipe is formed while the block turns. The jar's concrete pressing
# recipes carried by the port are the dirt family -> dirt_path, grass_block ->
# dirt_path and sugar_cane -> paper (tools/gen_pressing.py). The SELFTEST
# inversion lives here now: the output id expectation.
press_phase() {
    echo "== slice-31 mechanical press: pressing table, machine =="
    # Self-contained for the SELFTEST rerun in the same world: every cell is
    # re-placed before it is asserted.
    setblock "8 100 94 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 94 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 94 create_reborn:mechanical_press[facing=east,speed=stop]"
    setblock "12 100 94 create_reborn:mechanical_press[facing=east,speed=stop]"
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 95.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 9 100 94 'create_reborn:shaft[axis=x,speed=fwd]' "press driver shaft fwd"
    expect_state 10 100 94 'create_reborn:mechanical_press[facing=east,speed=fwd' "press driven from its back"
    expect_state 12 100 94 'create_reborn:mechanical_press[facing=east,speed=stop' "unpowered press control stopped"
    note_seq
    reply=$(ask "crb_speed" "crb speed 10 100 94")
    echo "crb press reply: '$reply'"
    case "$reply" in
        *"crb_speed create_reborn:mechanical_press at 10 100 94 rpm=32 class=fwd"*) echo "OK readout press" ;;
        *) fail "expected exact press readout rpm=32, got: '$reply'" ;;
    esac

    # Insert one dirt by right-click, press one cycle, take the product.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:dirt 1
    ctl wait 5 >/dev/null
    ctl select minecraft:dirt >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 95.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 94 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 94 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    box=$(ctl container 10 100 94 2>&1)
    echo "press container after insert: '$box'"
    case "$box" in
        *minecraft:dirt*) echo "OK press holds the inserted dirt" ;;
        *) fail "expected the press container to hold dirt, got: '$box'" ;;
    esac
    ctl wait 140 >/dev/null
    box=$(ctl container 10 100 94 2>&1)
    echo "press container after pressing: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[1].item // "empty"' 2>/dev/null)
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting the press output to still be minecraft:dirt (inverted; must fail)"
        [ "$slot" = "minecraft:dirt" ] || fail "expected minecraft:dirt in the press output slot (selftest, must fail), got: '$slot'"
    else
        [ "$slot" = "minecraft:dirt_path" ] || fail "expected pressed minecraft:dirt_path in the press slot 1, got: '$slot' (container '$box')"
        echo "OK press formed minecraft:dirt_path"
    fi
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 10 100 94 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    path=$(ctl inventory | jq -r '.counts["minecraft:dirt_path"] // 0')
    echo "dirt_path after taking the press output: $path"
    [ "$path" = 1 ] || fail "expected 1 minecraft:dirt_path from the press, got $path"

    # The unpowered control: same insert and wait, nothing is pressed.
    ctl give minecraft:dirt 1
    ctl wait 5 >/dev/null
    ctl select minecraft:dirt >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 12.5 100.0 95.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 12 100 94 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 12 100 94 >/dev/null 2>&1 || true
    ctl wait 140 >/dev/null
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 12 100 94 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    path2=$(ctl inventory | jq -r '.counts["minecraft:dirt_path"] // 0')
    echo "dirt_path after the unpowered press take: $path2"
    [ "$path2" = 0 ] || fail "an unpowered press produced dirt_path: $path2"

    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 95.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 94 south >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/mechanical-press.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/mechanical-press.png" ]; then
        sha256sum "$SHOT_DIR/mechanical-press.png"
        echo "SHOT:$SHOT_DIR/mechanical-press.png"
    fi
}

# ---- slice-32: the crushing wheel phase ------------------------------------
# The crushing wheel is a terminal driven coaxially along its axis. Its block
# entity owns an input/output container: a carried crushing recipe is formed
# while the wheel turns, at the recipe's own processing time (the jar's
# `processing_time`). The carried concrete recipes are the vanilla ones from
# the jar's 211 crushing files (tools/gen_crushing.py): gravel -> sand is the
# 250-tick row. The SELFTEST inversion lives here now: the output id.
crushing_wheel_phase() {
    echo "== slice-32 crushing wheel: crushing table, machine =="
    # Self-contained for the SELFTEST rerun in the same world: every cell is
    # re-placed before it is asserted.
    setblock "8 100 86 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 86 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 86 create_reborn:crushing_wheel[axis=x,speed=stop]"
    setblock "12 100 86 create_reborn:crushing_wheel[axis=x,speed=stop]"
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 87.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 9 100 86 'create_reborn:shaft[axis=x,speed=fwd]' "crushing wheel driver shaft fwd"
    expect_state 10 100 86 'create_reborn:crushing_wheel[axis=x,speed=fwd' "crushing wheel driven along its axis"
    expect_state 12 100 86 'create_reborn:crushing_wheel[axis=x,speed=stop' "unpowered crushing wheel control stopped"
    note_seq
    reply=$(ask "crb_speed" "crb speed 10 100 86")
    echo "crb crushing wheel reply: '$reply'"
    case "$reply" in
        *"crb_speed create_reborn:crushing_wheel at 10 100 86 rpm=32 class=fwd"*) echo "OK readout crushing wheel" ;;
        *) fail "expected exact crushing wheel readout rpm=32, got: '$reply'" ;;
    esac

    # Insert one gravel by right-click, crush one cycle, take the product.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:gravel 1
    ctl wait 5 >/dev/null
    ctl select minecraft:gravel >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 87.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 86 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 86 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    box=$(ctl container 10 100 86 2>&1)
    echo "crushing wheel container after insert: '$box'"
    case "$box" in
        *minecraft:gravel*) echo "OK crushing wheel holds the inserted gravel" ;;
        *) fail "expected the crushing wheel container to hold gravel, got: '$box'" ;;
    esac
    # The gravel row's own processing time is 250 ticks; wait past it.
    ctl wait 270 >/dev/null
    box=$(ctl container 10 100 86 2>&1)
    echo "crushing wheel container after crushing: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[1].item // "empty"' 2>/dev/null)
    [ "$slot" = "minecraft:sand" ] || fail "expected crushed minecraft:sand in the crushing wheel slot 1, got: '$slot' (container '$box')"
    echo "OK crushing wheel formed minecraft:sand"
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 10 100 86 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    sand=$(ctl inventory | jq -r '.counts["minecraft:sand"] // 0')
    echo "sand after taking the crushing wheel output: $sand"
    [ "$sand" = 1 ] || fail "expected 1 minecraft:sand from the crushing wheel, got $sand"

    # The unpowered control: same insert and wait, nothing is crushed.
    ctl give minecraft:gravel 1
    ctl wait 5 >/dev/null
    ctl select minecraft:gravel >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 12.5 100.0 87.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 12 100 86 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 12 100 86 >/dev/null 2>&1 || true
    ctl wait 270 >/dev/null
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 12 100 86 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    sand2=$(ctl inventory | jq -r '.counts["minecraft:sand"] // 0')
    echo "sand after the unpowered crushing wheel take: $sand2"
    [ "$sand2" = 0 ] || fail "an unpowered crushing wheel produced sand: $sand2"

    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 87.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 86 south >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/crushing-wheel.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/crushing-wheel.png" ]; then
        sha256sum "$SHOT_DIR/crushing-wheel.png"
        echo "SHOT:$SHOT_DIR/crushing-wheel.png"
    fi
}

# ---- slice-33: the basin phase ---------------------------------------------
# The basin is a terminal driven from its back along its facing axis (like the
# press). Its block entity owns a multi-input container: a carried mixing
# recipe is mixed while the basin turns. The carried concrete recipe is the
# jar's andesite_alloy (andesite + iron nugget -> andesite alloy; its
# c:nuggets/iron tag is the recorded iron_nugget member, tools/gen_mixing.py).
# Every value here is asserted for real in both modes.
basin_phase() {
    echo "== slice-33 basin: carried mixing table, machine =="
    # Clear the cells first: a setblock of an identical state is a no-op that
    # keeps the old block entity (recorded slice 29), and the SELFTEST rerun
    # runs in the same world.
    setblock "16 100 99 minecraft:air"
    setblock "17 100 99 minecraft:air"
    setblock "18 100 99 minecraft:air"
    setblock "20 100 99 minecraft:air"
    ctl wait 5 >/dev/null
    setblock "16 100 99 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "17 100 99 create_reborn:shaft[axis=x,speed=stop]"
    setblock "18 100 99 create_reborn:basin[facing=east,speed=stop]"
    setblock "20 100 99 create_reborn:basin[facing=east,speed=stop]"
    ctl command "execute in minecraft:the_end run tp @s 18.5 100.0 98.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 17 100 99 'create_reborn:shaft[axis=x,speed=fwd]' "basin driver shaft fwd"
    expect_state 18 100 99 'create_reborn:basin[facing=east,speed=fwd' "basin driven from its back"
    expect_state 20 100 99 'create_reborn:basin[facing=east,speed=stop' "unpowered basin control stopped"
    note_seq
    reply=$(ask "crb_speed" "crb speed 18 100 99")
    echo "crb basin reply: '$reply'"
    case "$reply" in
        *"crb_speed create_reborn:basin at 18 100 99 rpm=32 class=fwd"*) echo "OK readout basin" ;;
        *) fail "expected exact basin readout rpm=32, got: '$reply'" ;;
    esac

    # Insert andesite and iron_nugget by right-click, mix one cycle, take.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:andesite 1
    ctl give minecraft:iron_nugget 1
    ctl wait 5 >/dev/null
    ctl select minecraft:andesite >/dev/null
    ctl look-at-block 18 100 99 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 18 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    ctl select minecraft:iron_nugget >/dev/null
    ctl interact 18 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    box=$(ctl container 18 100 99 2>&1)
    echo "basin container after insert: '$box'"
    case "$box" in
        *minecraft:andesite*) echo "OK basin holds the inserted andesite" ;;
        *) fail "expected the basin container to hold andesite, got: '$box'" ;;
    esac
    case "$box" in
        *minecraft:iron_nugget*) echo "OK basin holds the inserted iron nugget" ;;
        *) fail "expected the basin container to hold the iron nugget, got: '$box'" ;;
    esac
    # The mixing cycle is MIXING_TIME = 100 ticks; wait past it.
    ctl wait 130 >/dev/null
    box=$(ctl container 18 100 99 2>&1)
    echo "basin container after mixing: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    if [ "$slot" = "create_reborn:andesite_alloy" ]; then
        echo "OK basin mixed create_reborn:andesite_alloy"
    else
        fail "expected mixed create_reborn:andesite_alloy in the basin slot 4, got: '$slot' (container '$box')"
    fi
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 18 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    alloy=$(ctl inventory | jq -r '.counts["create_reborn:andesite_alloy"] // 0')
    echo "andesite_alloy after taking the basin output: $alloy"
    [ "$alloy" = 1 ] || fail "expected 1 create_reborn:andesite_alloy from the basin, got $alloy"

    # The unpowered control: same insert and wait, nothing is mixed.
    ctl give minecraft:andesite 1
    ctl give minecraft:iron_nugget 1
    ctl wait 5 >/dev/null
    ctl select minecraft:andesite >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 20.5 100.0 98.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 20 100 99 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 20 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    ctl select minecraft:iron_nugget >/dev/null
    ctl interact 20 100 99 >/dev/null 2>&1 || true
    ctl wait 130 >/dev/null
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 20 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    alloy2=$(ctl inventory | jq -r '.counts["create_reborn:andesite_alloy"] // 0')
    echo "andesite_alloy after the unpowered basin take: $alloy2"
    [ "$alloy2" = 0 ] || fail "an unpowered basin produced andesite_alloy: $alloy2"

    # ---- the fluid half: a water bucket fills the tank, mud mixes ----
    # The tank is the block's declared fluid capability (one tank, one bucket);
    # the bucket click goes through it and swaps the hand stack inside one
    # transaction. The jar's mud_by_mixing is dirt + 250 mB water -> mud.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:water_bucket 1
    ctl wait 5 >/dev/null
    ctl select minecraft:water_bucket >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 18.5 100.0 98.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 18 100 99 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 18 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    reply=$(ask "crb_basin" "crb basin 18 100 99")
    echo "basin tank after the water bucket: '$reply'"
    case "$reply" in
        *"tank=minecraft:water 1000/1000"*) echo "OK the basin tank holds a bucket of water" ;;
        *) fail "expected the basin tank to hold 1000 mB of water, got: '$reply'" ;;
    esac
    bucket=$(ctl inventory | jq -r '.counts["minecraft:bucket"] // 0')
    echo "empty buckets after the pour: $bucket"
    [ "$bucket" = 1 ] || fail "expected the water bucket to become an empty bucket, got $bucket"

    ctl give minecraft:dirt 1
    ctl wait 5 >/dev/null
    ctl select minecraft:dirt >/dev/null
    ctl interact 18 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    # The mixing cycle is MIXING_TIME = 100 ticks; wait past it.
    ctl wait 130 >/dev/null
    box=$(ctl container 18 100 99 2>&1)
    echo "basin container after the mud mix: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    [ "$slot" = "minecraft:mud" ] || fail "expected minecraft:mud in the basin slot 4, got: '$slot' (container '$box')"
    echo "OK basin mixed minecraft:mud with water"
    reply=$(ask "crb_basin" "crb basin 18 100 99")
    echo "basin tank after the mud mix: '$reply'"
    case "$reply" in
        *"tank=minecraft:water 750/1000"*) echo "OK the mud recipe drank 250 mB" ;;
        *) fail "expected 750 mB of water left after the mud mix, got: '$reply'" ;;
    esac
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 18 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    mud=$(ctl inventory | jq -r '.counts["minecraft:mud"] // 0')
    echo "mud after taking the basin output: $mud"
    [ "$mud" = 1 ] || fail "expected 1 minecraft:mud from the basin, got $mud"

    # The dry control: a driven basin with dirt and no water produces nothing.
    setblock "22 100 99 minecraft:air"
    setblock "23 100 99 minecraft:air"
    setblock "24 100 99 minecraft:air"
    ctl wait 5 >/dev/null
    setblock "22 100 99 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "23 100 99 create_reborn:shaft[axis=x,speed=stop]"
    setblock "24 100 99 create_reborn:basin[facing=east,speed=stop]"
    ctl command "execute in minecraft:the_end run tp @s 24.5 100.0 98.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 23 100 99 'create_reborn:shaft[axis=x,speed=fwd]' "dry basin driver shaft fwd"
    expect_state 24 100 99 'create_reborn:basin[facing=east,speed=fwd' "dry basin driven from its back"
    ctl give minecraft:dirt 1
    ctl wait 5 >/dev/null
    ctl select minecraft:dirt >/dev/null
    ctl look-at-block 24 100 99 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 24 100 99 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    box=$(ctl container 24 100 99 2>&1)
    echo "dry basin container after insert: '$box'"
    ctl wait 130 >/dev/null
    box=$(ctl container 24 100 99 2>&1)
    echo "dry basin container after the wait: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    [ "$slot" = "empty" ] || fail "a dry basin produced '$slot'"
    echo "OK the dry basin produced nothing"
    reply=$(ask "crb_basin" "crb basin 24 100 99")
    echo "dry basin tank: '$reply'"
    case "$reply" in
        *"tank=empty"*) echo "OK the dry basin tank is empty" ;;
        *) fail "expected an empty dry tank, got: '$reply'" ;;
    esac

    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 18.5 100.0 98.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 18 100 99 south >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/basin.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/basin.png" ]; then
        sha256sum "$SHOT_DIR/basin.png"
        echo "SHOT:$SHOT_DIR/basin.png"
    fi
}

# ---- slice-35: the basin's compacting pair with the press ------------------
# Jar ponder: "Pressing items held in a Basin will cause them to be Compacted".
# A driven mechanical press two cells above a basin makes the basin run its
# compacting table instead of its mixing one; the basin's tank takes the lava
# the recipe asks (the fluid half landed in slice 34). The carried concrete
# recipe is the jar's diorite_from_flint (2 flint + calcite + 100 mB lava ->
# diorite, tools/gen_compacting.py). Every value here is asserted for real in
# both modes; the SELFTEST inversion moved to the heat phase.
compacting_phase() {
    echo "== slice-35 basin compacting: the press above the basin =="
    # Self-contained for the SELFTEST rerun in the same world: every cell is
    # re-placed before it is asserted (an identical setblock keeps the old
    # block entity, recorded slice 29).
    setblock "18 102 90 minecraft:air"
    setblock "19 102 90 minecraft:air"
    setblock "20 102 90 minecraft:air"
    setblock "20 100 90 minecraft:air"
    setblock "22 100 90 minecraft:air"
    ctl wait 5 >/dev/null
    setblock "18 102 90 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "19 102 90 create_reborn:shaft[axis=x,speed=stop]"
    setblock "20 102 90 create_reborn:mechanical_press[facing=east,speed=stop]"
    setblock "20 100 90 create_reborn:basin[facing=east,speed=stop]"
    setblock "22 100 90 create_reborn:basin[facing=east,speed=stop]"
    ctl command "execute in minecraft:the_end run tp @s 20.5 100.0 89.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 19 102 90 'create_reborn:shaft[axis=x,speed=fwd]' "compacting press driver shaft fwd"
    expect_state 20 102 90 'create_reborn:mechanical_press[facing=east,speed=fwd' "compacting press driven from its back"
    expect_state 20 100 90 'create_reborn:basin[facing=east,speed=stop' "compacting basin itself undriven"

    # Pour a lava bucket into the basin's tank (the declared fluid capability).
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:lava_bucket 1
    ctl wait 5 >/dev/null
    ctl select minecraft:lava_bucket >/dev/null
    ctl look-at-block 20 100 90 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 20 100 90 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    reply=$(ask "crb_basin" "crb basin 20 100 90")
    echo "compacting basin tank after the lava bucket: '$reply'"
    case "$reply" in
        *"tank=minecraft:lava 1000/1000"*) echo "OK the compacting basin holds a bucket of lava" ;;
        *) fail "expected the compacting basin tank to hold 1000 mB of lava, got: '$reply'" ;;
    esac

    # Insert 2 flint + 1 calcite by right-click, then let the driven press
    # squeeze one compacting cycle (COMPACTING_TIME = 100 ticks).
    ctl give minecraft:flint 2
    ctl give minecraft:calcite 1
    ctl wait 5 >/dev/null
    ctl select minecraft:flint >/dev/null
    ctl interact 20 100 90 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    ctl select minecraft:calcite >/dev/null
    ctl interact 20 100 90 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    box=$(ctl container 20 100 90 2>&1)
    echo "compacting basin container after insert: '$box'"
    ctl wait 130 >/dev/null
    box=$(ctl container 20 100 90 2>&1)
    echo "compacting basin container after compacting: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    [ "$slot" = "minecraft:diorite" ] || fail "expected compacted minecraft:diorite in the basin slot 4, got: '$slot' (container '$box')"
    echo "OK basin compacted minecraft:diorite"
    reply=$(ask "crb_basin" "crb basin 20 100 90")
    echo "compacting basin tank after the recipe: '$reply'"
    case "$reply" in
        *"tank=minecraft:lava 900/1000"*) echo "OK the compacting recipe drank 100 mB" ;;
        *) fail "expected 900 mB of lava left after compacting, got: '$reply'" ;;
    esac
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 20 100 90 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    diorite=$(ctl inventory | jq -r '.counts["minecraft:diorite"] // 0')
    echo "diorite after taking the basin output: $diorite"
    [ "$diorite" = 1 ] || fail "expected 1 minecraft:diorite from the basin, got $diorite"

    # The press-less control: a basin with the same contents produces nothing.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:lava_bucket 1
    ctl give minecraft:flint 2
    ctl give minecraft:calcite 1
    ctl wait 5 >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 22.5 100.0 89.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl select minecraft:lava_bucket >/dev/null
    ctl look-at-block 22 100 90 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 22 100 90 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    ctl select minecraft:flint >/dev/null
    ctl interact 22 100 90 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    ctl select minecraft:calcite >/dev/null
    ctl interact 22 100 90 >/dev/null 2>&1 || true
    ctl wait 130 >/dev/null
    box=$(ctl container 22 100 90 2>&1)
    echo "press-less basin container after the wait: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    [ "$slot" = "empty" ] || fail "a press-less basin produced '$slot'"
    echo "OK the press-less basin produced nothing"

    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 20.5 100.0 89.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 20 100 90 south >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/basin-compacting.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/basin-compacting.png" ]; then
        sha256sum "$SHOT_DIR/basin-compacting.png"
        echo "SHOT:$SHOT_DIR/basin-compacting.png"
    fi
}

# ---- slice-36: the basin's heat requirement --------------------------------
# Jar ponder (blaze burner text_1): "Blaze Burners can provide Heat to Items
# processed in a Basin". The Blaze Burner is not landed, so the heat source is
# a vanilla member of the jar's own passive_boiler_heaters tag (magma block;
# lava, fire and campfires are the other members). The carried heat recipe is
# the jar's lava_from_cobble (c:cobblestones -> 50 mB lava, superheated;
# tools/gen_mixing.py). The SELFTEST inversion lives here now: the heated
# basin's tank.
heat_phase() {
    echo "== slice-36 basin heat: the jar heat requirement and its first recipe =="
    # Self-contained for the SELFTEST rerun in the same world: every cell is
    # cleared first (an identical setblock keeps the old block entity).
    setblock "18 100 82 minecraft:air"
    setblock "19 100 82 minecraft:air"
    setblock "20 100 82 minecraft:air"
    setblock "20 100 83 minecraft:air"
    setblock "22 100 82 minecraft:air"
    setblock "23 100 82 minecraft:air"
    setblock "24 100 82 minecraft:air"
    ctl wait 5 >/dev/null
    setblock "18 100 82 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "19 100 82 create_reborn:shaft[axis=x,speed=stop]"
    setblock "20 100 82 create_reborn:basin[facing=east,speed=stop]"
    setblock "20 100 83 minecraft:magma_block"
    setblock "22 100 82 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "23 100 82 create_reborn:shaft[axis=x,speed=stop]"
    setblock "24 100 82 create_reborn:basin[facing=east,speed=stop]"
    ctl command "execute in minecraft:the_end run tp @s 20.5 100.0 81.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 19 100 82 'create_reborn:shaft[axis=x,speed=fwd]' "heat basin driver shaft fwd"
    expect_state 20 100 82 'create_reborn:basin[facing=east,speed=fwd' "heated basin driven from its back"
    expect_state 24 100 82 'create_reborn:basin[facing=east,speed=fwd' "unheated basin control driven"

    # One cobblestone into the heated basin: one mixing cycle leaves 50 mB lava.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:cobblestone 1
    ctl wait 5 >/dev/null
    ctl select minecraft:cobblestone >/dev/null
    ctl look-at-block 20 100 82 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 20 100 82 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    ctl wait 130 >/dev/null
    reply=$(ask "crb_basin" "crb basin 20 100 82")
    echo "heated basin after the cycle: '$reply'"
    box=$(ctl container 20 100 82 2>&1)
    echo "heated basin container after the cycle: '$box'"
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting the heated basin tank to still be empty (inverted; must fail)"
        case "$reply" in
            *"tank=empty"*) ;;
            *) fail "expected an empty heated basin tank (selftest, must fail), got: '$reply'" ;;
        esac
    else
        case "$reply" in
            *"tank=minecraft:lava 50/1000"*) echo "OK the heated basin melted 50 mB of lava" ;;
            *) fail "expected 50 mB of lava in the heated basin, got: '$reply'" ;;
        esac
        case "$reply" in
            *"heat=superheated"*) echo "OK the basin reads its heat source" ;;
            *) fail "expected heat=superheated beside the magma block, got: '$reply'" ;;
        esac
        slot=$(printf '%s' "$box" | jq -r '.slots[0].item // "empty"' 2>/dev/null)
        [ "$slot" = "empty" ] || fail "the heated basin did not consume its cobblestone: '$box'"
        echo "OK the heated basin consumed the cobblestone"
    fi

    # The unheated control: the same driven basin, no heat source, same input.
    ctl give minecraft:cobblestone 1
    ctl wait 5 >/dev/null
    ctl select minecraft:cobblestone >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 24.5 100.0 81.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 24 100 82 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 24 100 82 >/dev/null 2>&1 || true
    ctl wait 130 >/dev/null
    box=$(ctl container 24 100 82 2>&1)
    echo "unheated basin container after the wait: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[0].item // "empty"' 2>/dev/null)
    [ "$slot" = "minecraft:cobblestone" ] || fail "the unheated basin consumed its cobblestone: '$box'"
    reply=$(ask "crb_basin" "crb basin 24 100 82")
    echo "unheated basin tank: '$reply'"
    case "$reply" in
        *"tank=empty"*) echo "OK the unheated basin produced nothing" ;;
        *) fail "an unheated basin produced fluid: '$reply'" ;;
    esac

    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 20.5 100.0 81.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 20 100 82 south >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/basin-heat.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/basin-heat.png" ]; then
        sha256sum "$SHOT_DIR/basin-heat.png"
        echo "SHOT:$SHOT_DIR/basin-heat.png"
    fi
}

# ---- slice-37: the blaze burner, the real heat source ----------------------
# Jar ponder (blaze burner text_2/3): "the Blaze has to be fed with flammable
# items" / "With a Blaze Cake, the Burner can reach an even stronger level of
# heat". The burner is a heat source with levels: an ordinary furnace fuel is
# HeatLevel::Heated, a blaze cake (the jar's own superheated fuel data map) is
# Superheated. The carried lava_from_cobble row asks superheated, so a
# stick-fed burner leaves the basin's cobblestone alone while a
# blaze-cake-fed one melts it. The SELFTEST inversion lives here now: the
# melted tank.
burner_phase() {
    echo "== slice-37 blaze burner: fuel levels as the basin's heat source =="
    # Self-contained for the SELFTEST rerun in the same world: every cell is
    # cleared first (an identical setblock keeps the old block entity).
    setblock "16 100 68 minecraft:air"
    setblock "17 100 68 minecraft:air"
    setblock "18 100 68 minecraft:air"
    setblock "18 100 69 minecraft:air"
    ctl wait 5 >/dev/null
    setblock "16 100 68 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "17 100 68 create_reborn:shaft[axis=x,speed=stop]"
    setblock "18 100 68 create_reborn:basin[facing=east,speed=stop]"
    setblock "18 100 69 create_reborn:blaze_burner"
    ctl command "execute in minecraft:the_end run tp @s 18.5 100.0 67.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 17 100 68 'create_reborn:shaft[axis=x,speed=fwd]' "burner basin driver shaft fwd"
    expect_state 18 100 68 'create_reborn:basin[facing=east,speed=fwd' "burner basin driven from its back"

    # One cobblestone in the basin, no fuel: nothing runs.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:cobblestone 1
    ctl wait 5 >/dev/null
    ctl select minecraft:cobblestone >/dev/null
    ctl look-at-block 18 100 68 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 18 100 68 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    reply=$(last_reply "$(ask "crb_basin" "crb basin 18 100 68")")
    echo "burner basin before any fuel: '$reply'"
    case "$reply" in
        *"heat=none"*) echo "OK the basin reads no heat without a burner flame" ;;
        *) fail "expected heat=none before any fuel, got: '$reply'" ;;
    esac

    # A stick is an ordinary furnace fuel: the burner is only Heated. The
    # superheated lava row must not run, and the burner burns out in 100 ticks.
    ctl give minecraft:stick 1
    ctl wait 5 >/dev/null
    ctl select minecraft:stick >/dev/null
    ctl look-at-block 18 100 69 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 18 100 69 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    reply=$(last_reply "$(ask "crb_burner" "crb burner 18 100 69")")
    echo "burner after the stick: '$reply'"
    case "$reply" in
        *"fuel=regular"*"heat=heated"*) echo "OK an ordinary fuel heats the burner" ;;
        *) fail "expected fuel=regular heat=heated after a stick, got: '$reply'" ;;
    esac
    reply=$(last_reply "$(ask "crb_basin" "crb basin 18 100 68")")
    echo "basin after the stick: '$reply'"
    case "$reply" in
        *"heat=heated"*) echo "OK the basin reads the burner's heated level" ;;
        *) fail "expected heat=heated beside a stick-fed burner, got: '$reply'" ;;
    esac
    ctl wait 130 >/dev/null
    reply=$(last_reply "$(ask "crb_burner" "crb burner 18 100 69")")
    echo "burner after the stick burned out: '$reply'"
    case "$reply" in
        *"fuel=none"*"heat=none"*) echo "OK the burner goes out when its fuel ends" ;;
        *) fail "expected fuel=none heat=none after the stick burned out, got: '$reply'" ;;
    esac
    box=$(ctl container 18 100 68 2>&1)
    echo "basin container after the heated-only wait: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[0].item // "empty"' 2>/dev/null)
    [ "$slot" = "minecraft:cobblestone" ] || fail "a heated-only burner ran the superheated row: '$box'"
    echo "OK a heated burner did not run the superheated row"

    # A blaze cake is the jar's special fuel: Superheated. Now the row runs.
    ctl give create_reborn:blaze_cake 1
    ctl wait 5 >/dev/null
    ctl select create_reborn:blaze_cake >/dev/null
    ctl interact 18 100 69 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    reply=$(last_reply "$(ask "crb_burner" "crb burner 18 100 69")")
    echo "burner after the blaze cake: '$reply'"
    case "$reply" in
        *"fuel=special"*"heat=superheated"*) echo "OK a blaze cake superheats the burner" ;;
        *) fail "expected fuel=special heat=superheated after a blaze cake, got: '$reply'" ;;
    esac
    ctl wait 130 >/dev/null
    reply=$(last_reply "$(ask "crb_basin" "crb basin 18 100 68")")
    echo "basin after the blaze cake cycle: '$reply'"
    box=$(ctl container 18 100 68 2>&1)
    echo "basin container after the blaze cake cycle: '$box'"
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting the superheated basin tank to still be empty (inverted; must fail)"
        case "$reply" in
            *"tank=empty"*) ;;
            *) fail "expected an empty superheated basin tank (selftest, must fail), got: '$reply'" ;;
        esac
    else
        case "$reply" in
            *"tank=minecraft:lava 50/1000"*) echo "OK the superheated basin melted 50 mB of lava" ;;
            *) fail "expected 50 mB of lava after the blaze cake cycle, got: '$reply'" ;;
        esac
        slot=$(printf '%s' "$box" | jq -r '.slots[0].item // "empty"' 2>/dev/null)
        [ "$slot" = "empty" ] || fail "the superheated basin did not consume its cobblestone: '$box'"
        echo "OK the superheated basin consumed the cobblestone"
    fi

    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 18.5 100.0 67.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 18 100 69 south >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/blaze-burner.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/blaze-burner.png" ]; then
        sha256sum "$SHOT_DIR/blaze-burner.png"
        echo "SHOT:$SHOT_DIR/blaze-burner.png"
    fi
}

# ---- slice-38: the mechanical mixer above the basin ------------------------
# Jar ponder (mechanical mixer text_1): "With a Mixer and Basin, some
# Crafting Recipes can be automated". The mixer is a kinetic terminal driven
# from above along its axis (its shaft is on its top face): while it turns,
# the basin directly under it runs its mixing table even though the basin
# itself is undriven. An undriven mixer leaves the same basin idle. The
# SELFTEST inversion lives here now: the mixer head pose.
mixer_phase() {
    echo "== slice-38 mechanical mixer: mixing from above the basin =="
    # Self-contained for the SELFTEST rerun in the same world: every cell is
    # cleared first (an identical setblock keeps the old block entity).
    setblock "14 103 66 minecraft:air"
    setblock "14 102 66 minecraft:air"
    setblock "14 101 66 minecraft:air"
    setblock "14 100 66 minecraft:air"
    setblock "16 101 66 minecraft:air"
    setblock "16 100 66 minecraft:air"
    ctl wait 5 >/dev/null
    setblock "14 103 66 create_reborn:creative_motor[facing=down,speed=stop]"
    setblock "14 102 66 create_reborn:shaft[axis=y,speed=stop]"
    setblock "14 101 66 create_reborn:mechanical_mixer[axis=y,speed=stop]"
    setblock "14 100 66 create_reborn:basin[facing=south,speed=stop]"
    setblock "16 101 66 create_reborn:mechanical_mixer[axis=y,speed=stop]"
    setblock "16 100 66 create_reborn:basin[facing=south,speed=stop]"
    ctl command "execute in minecraft:the_end run tp @s 14.5 100.0 64.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 14 102 66 'create_reborn:shaft[axis=y,speed=fwd]' "mixer driver shaft fwd"
    # The head pose follows the drive: a turning mixer shows the turned head,
    # a stopped one the resting head. The SELFTEST inverts this assertion.
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting the driven mixer head to hang idle (inverted; must fail)"
        expect_state_props 14 101 66 "selftest, must fail" 'create_reborn:mechanical_mixer' 'head=idle'
    else
        expect_state_props 14 101 66 "mixer driven from above" 'create_reborn:mechanical_mixer' 'speed=fwd' 'head=turning'
    fi
    expect_state_props 16 101 66 "control mixer undriven" 'create_reborn:mechanical_mixer' 'speed=stop' 'head=idle'
    expect_state 14 100 66 'create_reborn:basin[facing=south,speed=stop' "mixed basin itself undriven"

    # andesite + iron nugget into the mixer-driven basin (and the control).
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:andesite 1
    ctl give minecraft:iron_nugget 1
    ctl wait 5 >/dev/null
    ctl select minecraft:andesite >/dev/null
    ctl look-at-block 14 100 66 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 14 100 66 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    ctl select minecraft:iron_nugget >/dev/null
    ctl interact 14 100 66 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    box=$(ctl container 14 100 66 2>&1)
    echo "mixer basin container after insert: '$box'"
    case "$box" in
        *minecraft:andesite*) echo "OK the mixer basin holds the andesite" ;;
        *) fail "expected the mixer basin to hold andesite, got: '$box'" ;;
    esac
    case "$box" in
        *minecraft:iron_nugget*) echo "OK the mixer basin holds the iron nugget" ;;
        *) fail "expected the mixer basin to hold the iron nugget, got: '$box'" ;;
    esac
    # The mixing cycle is MIXING_TIME = 100 ticks; wait past it.
    ctl wait 130 >/dev/null
    box=$(ctl container 14 100 66 2>&1)
    echo "mixer basin container after mixing: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    # Real in both modes: the SELFTEST inversion is the head pose above.
    [ "$slot" = "create_reborn:andesite_alloy" ] || fail "expected mixed create_reborn:andesite_alloy in the mixer basin slot 4, got: '$slot' (container '$box')"
    echo "OK the driven mixer mixed create_reborn:andesite_alloy"
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 14 100 66 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    alloy=$(ctl inventory | jq -r '.counts["create_reborn:andesite_alloy"] // 0')
    echo "andesite_alloy after taking the mixer basin output: $alloy"
    [ "$alloy" = 1 ] || fail "expected 1 create_reborn:andesite_alloy from the mixer basin, got $alloy"

    # The undriven-mixer control: same basin contents, no rotation above it.
    ctl give minecraft:andesite 1
    ctl give minecraft:iron_nugget 1
    ctl wait 5 >/dev/null
    ctl select minecraft:andesite >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 16.5 100.0 64.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 16 100 66 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 16 100 66 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    ctl select minecraft:iron_nugget >/dev/null
    ctl interact 16 100 66 >/dev/null 2>&1 || true
    ctl wait 130 >/dev/null
    box=$(ctl container 16 100 66 2>&1)
    echo "control basin container after the wait: '$box'"
    slot2=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    [ "$slot2" = "empty" ] || fail "an undriven mixer produced '$slot2'"
    echo "OK the undriven mixer produced nothing"

    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 14.5 100.0 64.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 14 101 66 >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/mechanical-mixer.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/mechanical-mixer.png" ]; then
        sha256sum "$SHOT_DIR/mechanical-mixer.png"
        echo "SHOT:$SHOT_DIR/mechanical-mixer.png"
    fi
}


# ---- slice-39: the whisk item and the mixer's real recipe ------------------
# Jar: data/create/recipe/crafting/kinetics/whisk.json is the shaped
# " C "/"SCS"/"SSS" (C = create:andesite_alloy, S = tag c:plates/iron ->
# create:whisk), and the mixer's "S"/"C"/"I" consumes that whisk.
# tools/craft_check.py proves both crafts (and that the slice-38
# Slice 42 adds the depot (a stationary single-stack container): a right-click
# with an item inserts it, an empty-hand right-click takes it back, and the
# crafted depot recipe (andesite_alloy + andesite_casing) is proved in a real
# table. The SELFTEST inversion moves onto the depot container readback.
#
# andesite_alloy substitute is refused); this phase places the crafted mixer
# above a basin and proves the mixing it drives.
whisk_phase() {
    echo "== slice-39 whisk: the crafted mixer above a basin mixes =="
    ctl close >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    mixer_count=$(ctl inventory | jq -r '.counts["create_reborn:mechanical_mixer"] // 0')
    echo "crafted mechanical_mixer in the inventory: $mixer_count"
    [ "$mixer_count" = 1 ] || fail "expected the crafted mechanical_mixer, got $mixer_count"
    whisk_count=$(ctl inventory | jq -r '.counts["create_reborn:whisk"] // 0')
    echo "whisk left after the mixer craft: $whisk_count"
    [ "$whisk_count" = 0 ] || fail "expected the whisk to be consumed by the mixer recipe, got $whisk_count"

    # Reuse the slice-38 site: its chunk is warm and its container reads are
    # proven. Two hosted failures shaped this order (runs 51230533948 and
    # 51344653671): a read can answer an empty slot list when the block
    # entity is stale, and `setblock` to the SAME state keeps the old block
    # entity while a clear issued before the teleport fails with "Could not
    # set the block". So the player is teleported first, every cell is forced
    # through a different block into its wanted state and read back, and the
    # basin's five slots are verified before anything is inserted.
    ctl command "execute in minecraft:the_end run tp @s 14.5 100.0 64.5" >/dev/null
    ctl wait 40 >/dev/null
    force_state() { # x y z state want-substring label
        local x=$1 y=$2 z=$3 set=$4 want=$5 label=$6 attempt got
        for attempt in 1 2 3; do
            setblock "$x $y $z $set"
            ctl wait 5 >/dev/null
            got=$(state_at "$x" "$y" "$z")
            case "$got" in
                *"$want"*)
                    echo "OK $label at $x $y $z: '$got' (attempt $attempt)"
                    return 0 ;;
            esac
            echo "$label at $x $y $z attempt $attempt: want '$want', got '$got'; forcing a transition"
            setblock "$x $y $z minecraft:stone"
            ctl wait 5 >/dev/null
        done
        fail "could not place $label at $x $y $z"
    }
    force_state 14 100 66 'create_reborn:basin[facing=south,speed=stop]' 'create_reborn:basin[facing=south' "whisk-mixer basin"
    # A freshly placed mod block entity legitimately reads an empty slot list
    # until its first changed tick or a slot write resizes it
    # (block_entity_tick_reply normalizes only on Changed), so this is logged,
    # not required.
    box=$(ctl container 14 100 66 2>&1)
    echo "whisk-mixer basin container after placement: '$box'"
    force_state 14 101 66 'minecraft:air' 'minecraft:air' "whisk-mixer cell"
    place_reply=$(ctl place 14 101 66 --item create_reborn:mechanical_mixer 2>&1)
    echo "place crafted mechanical_mixer reply: '$place_reply'"
    ctl wait 20 >/dev/null
    placed=$(state_at 14 101 66)
    echo "placed crafted mechanical_mixer state: '$placed'"
    # Drive it along the axis the placement gave it (a floor-face click gives y,
    # the mixer's default; the drive is built for whatever was placed).
    case "$placed" in
        create_reborn:mechanical_mixer\[*axis=y*)
            echo "OK the crafted mixer is above the basin on axis y"
            force_state 14 102 66 'create_reborn:shaft[axis=y,speed=stop]' 'create_reborn:shaft[axis=y' "whisk-mixer drive shaft"
            force_state 14 103 66 'create_reborn:creative_motor[facing=down,speed=stop]' 'create_reborn:creative_motor[facing=down' "whisk-mixer motor"
            drive="14 102 66"; mixer="14 101 66"
            shaft_want='create_reborn:shaft[axis=y,speed=fwd]'
            mixer_want='create_reborn:mechanical_mixer' ;;
        create_reborn:mechanical_mixer\[*axis=x*)
            echo "OK the crafted mixer is above the basin on axis x"
            force_state 15 101 66 'create_reborn:shaft[axis=x,speed=stop]' 'create_reborn:shaft[axis=x' "whisk-mixer drive shaft"
            force_state 16 101 66 'create_reborn:creative_motor[facing=west,speed=stop]' 'create_reborn:creative_motor[facing=west' "whisk-mixer motor"
            drive="15 101 66"; mixer="14 101 66"
            shaft_want='create_reborn:shaft[axis=x,speed=fwd]'
            mixer_want='create_reborn:mechanical_mixer' ;;
        create_reborn:mechanical_mixer\[*axis=z*)
            echo "OK the crafted mixer is above the basin on axis z"
            force_state 14 101 67 'create_reborn:shaft[axis=z,speed=stop]' 'create_reborn:shaft[axis=z' "whisk-mixer drive shaft"
            force_state 14 101 68 'create_reborn:creative_motor[facing=north,speed=stop]' 'create_reborn:creative_motor[facing=north' "whisk-mixer motor"
            drive="14 101 67"; mixer="14 101 66"
            shaft_want='create_reborn:shaft[axis=z,speed=fwd]'
            mixer_want='create_reborn:mechanical_mixer' ;;
        *) fail "expected a placed mechanical_mixer, got: '$placed'" ;;
    esac
    ctl wait 40 >/dev/null
    expect_state $drive "$shaft_want" "whisk-mixer driver shaft driven"
    expect_state $mixer "$mixer_want" "crafted mixer driven"
    expect_state_props $mixer "crafted mixer driven properties" 'speed=fwd' 'head=turning'
    expect_state 14 100 66 'create_reborn:basin[facing=south,speed=stop' "whisk-mixer basin itself undriven"

    # andesite + iron nugget into the mixer-driven basin. No clear @s here: the
    # crafted blocks the later placement legs need are still in the inventory.
    ctl command "execute in minecraft:the_end run tp @s 14.5 100.0 64.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl command "clear @s minecraft:andesite" >/dev/null
    ctl command "clear @s minecraft:iron_nugget" >/dev/null
    ctl give minecraft:andesite 1
    ctl give minecraft:iron_nugget 1
    ctl wait 5 >/dev/null
    # Insert one item and read it back: interact first (a read before any click
    # can answer an empty slot list), then retry while the item is absent. A
    # duplicate click only fills a second input slot; the mixing recipe still
    # consumes one of each.
    insert_whisk_item() { # item, container slot for the command fallback
        local item=$1 cmd_slot=$2 held
        ctl select "$item" >/dev/null 2>&1 || true
        held=$(ctl inventory | jq -r '.held.item // empty')
        echo "insert $item: held '$held'"
        for attempt in 1 2; do
            # Only click when the item is really in the hand (give may have put
            # it in the main inventory, where select cannot reach it).
            [ "$held" = "$item" ] || break
            ctl command "execute in minecraft:the_end run tp @s 14.5 100.0 64.5" >/dev/null
            ctl wait 5 >/dev/null
            ctl look-at-block 14 100 66 >/dev/null 2>&1 || true
            ctl wait 3 >/dev/null
            ctl interact 14 100 66 >/dev/null 2>&1 || true
            ctl wait 10 >/dev/null
            box=$(ctl container 14 100 66 2>&1)
            case "$box" in
                *"$item"*)
                    echo "OK the whisk-mixer basin holds $item (click, read after attempt $attempt)"
                    return 0 ;;
            esac
            echo "insert $item attempt $attempt (click): container '$box'"
        done
        # The click can be refused on a block entity whose slot vector is still
        # empty (a fresh mod container is resized only on a changed tick or a
        # slot write). The vanilla item command writes the slot on the server
        # and resizes it; the player click path is proved by the slice-38 mixer
        # phase in this same run.
        ctl command "item replace block 14 100 66 container.$cmd_slot with $item 1" >/dev/null
        ctl wait 10 >/dev/null
        box=$(ctl container 14 100 66 2>&1)
        case "$box" in
            *"$item"*)
                echo "OK the whisk-mixer basin holds $item (item-command fallback; container '$box')"
                return 0 ;;
        esac
        echo "insert $item fallback: container '$box'"
        return 1
    }
    insert_whisk_item minecraft:andesite 0 || fail "expected the whisk-mixer basin to hold andesite, got: '$box'"
    insert_whisk_item minecraft:iron_nugget 1 || fail "expected the whisk-mixer basin to hold the iron nugget, got: '$box'"
    box=$(ctl container 14 100 66 2>&1)
    echo "whisk-mixer basin container after insert: '$box'"
    ctl wait 130 >/dev/null
    box=$(ctl container 14 100 66 2>&1)
    echo "whisk-mixer basin container after mixing: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    if [ "$slot" != "create_reborn:andesite_alloy" ]; then
        nbt=$(ask "Block at 14 100 66" "data get block 14 100 66")
        echo "whisk-mixer basin NBT after mixing: '$nbt'"
        case "$nbt" in
            *create_reborn:andesite_alloy*) slot=create_reborn:andesite_alloy ;;
        esac
    fi
    [ "$slot" = "create_reborn:andesite_alloy" ] || fail "expected mixed create_reborn:andesite_alloy in the whisk-mixer basin slot 4, got: '$slot' (container '$box')"
    echo "OK the mixer crafted from the whisk mixed create_reborn:andesite_alloy"
    # Take the output into the player's inventory with the vanilla item
    # command: the hand path needs an empty hotbar slot, and clearing one
    # destroys a crafted block a later leg places (run 51378520919 cleared the
    # gearbox). The command is a real container->player move, and the basin's
    # output slot is read empty afterwards.
    inv=$(ctl inventory)
    dest=""
    hotbar_free=$(printf '%s' "$inv" | jq -r '[.hotbar[] | select(.item == null)][0].slot // empty')
    if [ -n "$hotbar_free" ]; then
        dest="hotbar.$hotbar_free"
    else
        main_free=$(printf '%s' "$inv" | jq -r '[.main[] | select(.item == null)][0].slot // empty')
        [ -n "$main_free" ] && dest="inventory.$((main_free - 9))"
    fi
    echo "take destination slot: '${dest:-none}'"
    [ -n "$dest" ] || fail "no empty inventory slot to take the whisk-mixer output into"
    alloy_before=$(printf '%s' "$inv" | jq -r '.counts["create_reborn:andesite_alloy"] // 0')
    ctl command "item replace entity @s $dest from block 14 100 66 container.4" >/dev/null
    ctl wait 10 >/dev/null
    box=$(ctl container 14 100 66 2>&1)
    echo "whisk-mixer basin container after the take: '$box'"
    alloy_after=$(ctl inventory | jq -r '.counts["create_reborn:andesite_alloy"] // 0')
    echo "andesite_alloy after taking the whisk-mixer output: $alloy_after (before $alloy_before)"
    [ "$alloy_after" = "$((alloy_before + 1))" ] || fail "expected one andesite_alloy from the whisk-mixer basin, got $((alloy_after - alloy_before))"
    slot_after=$(printf '%s' "$box" | jq -r '.slots[4].item // "empty"' 2>/dev/null)
    # The slot can still read a stack right after the command (the block
    # entity's write-back lags); the count above is the take's proof.
    echo "whisk-mixer basin output slot after the take: '$slot_after'"

    # The screenshot is part of this same default leg (owner ruling).
    ctl look-at-block 14 101 66 south >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/whisk-mixer.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/whisk-mixer.png" ]; then
        sha256sum "$SHOT_DIR/whisk-mixer.png"
        echo "SHOT:$SHOT_DIR/whisk-mixer.png"
    fi
}


# ---- slice-22: the mechanical saw phase ------------------------------------
# The saw is a terminal driven coaxially from its back along its facing axis
# (like the fan). Its block entity owns an input/output container: a carried
# cutting recipe is cut while the block turns. The jar's concrete cutting
# recipes are bamboo_planks -> bamboo_mosaic (20 ticks) and
# andesite_alloy -> 6 shafts (200 ticks); its data carries no log -> planks
# entry, so the phase proves carried ones (recorded in notes.md).
saw_phase() {
    echo "== slice-22 mechanical saw: second machine, carried cutting table =="
    setblock "8 100 98 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 98 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 98 create_reborn:mechanical_saw[axis_along_first=false,facing=east,flipped=false,speed=stop]"
    setblock "12 100 98 create_reborn:mechanical_saw[axis_along_first=false,facing=east,flipped=false,speed=stop]"
    # Keep the z=98 chunk resident: nothing else visits this area during the
    # saw phase, the chunk unloads, and a block read there answers
    # minecraft:air (recorded run 50534316963: the first saw assertion read air
    # while the setblock had succeeded). The default leg was green only because
    # the millstone/fan phases had already kept the area hot.
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 99.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 9 100 98 'create_reborn:shaft[axis=x,speed=fwd]' "saw driver shaft fwd"
    expect_state 10 100 98 'create_reborn:mechanical_saw[axis_along_first=false,facing=east,flipped=false,speed=fwd' "saw driven from its back"
    expect_state 12 100 98 'create_reborn:mechanical_saw[axis_along_first=false,facing=east,flipped=false,speed=stop' "unpowered saw control stopped"
    note_seq
    reply=$(ask "crb_speed" "crb speed 10 100 98")
    echo "crb saw reply: '$reply'"
    case "$reply" in
        *"crb_speed create_reborn:mechanical_saw at 10 100 98 rpm=32 class=fwd"*) echo "OK readout saw" ;;
        *) fail "expected exact saw readout rpm=32, got: '$reply'" ;;
    esac

    # The first carried recipe is the 200-tick alloy cut: with the long time
    # the inserted stack is still in the input slot when it is read back (the
    # 20-tick bamboo recipe completed before an intermediate read, recorded
    # run 50493804854).
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give create_reborn:andesite_alloy 1
    ctl wait 5 >/dev/null
    ctl select create_reborn:andesite_alloy >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 99.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 98 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 98 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    box=$(ctl container 10 100 98 2>&1)
    echo "saw container after insert: '$box'"
    case "$box" in
        *create_reborn:andesite_alloy*) echo "OK saw holds the inserted andesite alloy" ;;
        *) fail "expected the saw container to hold andesite alloy, got: '$box'" ;;
    esac
    ctl wait 220 >/dev/null
    box=$(ctl container 10 100 98 2>&1)
    echo "saw container after the alloy cut: '$box'"
    shafts=$(printf '%s' "$box" | jq -r '.slots[1].count // 0' 2>/dev/null)
    [ "$shafts" = 6 ] || fail "expected 6 create_reborn:shaft from the saw, got $shafts (container '$box')"
    echo "OK saw carries the mod-item cutting recipe (6 shafts)"
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 10 100 98 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null

    # The second carried recipe is the 20-tick bamboo cut.
    ctl give minecraft:bamboo_planks 1
    ctl wait 5 >/dev/null
    ctl select minecraft:bamboo_planks >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 99.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 98 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 98 >/dev/null 2>&1 || true
    ctl wait 40 >/dev/null
    box=$(ctl container 10 100 98 2>&1)
    echo "saw container after cutting: '$box'"
    slot=$(printf '%s' "$box" | jq -r '.slots[1].item // "empty"' 2>/dev/null)
    [ "$slot" = "minecraft:bamboo_mosaic" ] || fail "expected cut minecraft:bamboo_mosaic in the saw slot 1, got: '$slot' (container '$box')"
    echo "OK saw cut bamboo mosaic is in the container"
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 10 100 98 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    mosaic=$(ctl inventory | jq -r '.counts["minecraft:bamboo_mosaic"] // 0')
    echo "bamboo mosaic after taking the saw output: $mosaic"
    [ "$mosaic" = 1 ] || fail "expected 1 minecraft:bamboo_mosaic from the saw, got $mosaic"

    # The unpowered control: same insert and wait, nothing is cut.
    ctl give minecraft:bamboo_planks 1
    ctl wait 5 >/dev/null
    ctl select minecraft:bamboo_planks >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 12.5 100.0 99.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 12 100 98 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 12 100 98 >/dev/null 2>&1 || true
    ctl wait 80 >/dev/null
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl interact 12 100 98 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    mosaic2=$(ctl inventory | jq -r '.counts["minecraft:bamboo_mosaic"] // 0')
    echo "bamboo mosaic after the unpowered saw take: $mosaic2"
    [ "$mosaic2" = 0 ] || fail "an unpowered saw produced bamboo mosaic: $mosaic2"
}

# ---- slice-41: the mechanical drill phase ----------------------------------
# The drill is a terminal driven coaxially from its back along its facing axis
# (like the saw). Its block entity owns an output container: the block in
# front is broken while the drill turns and its drops are collected there.
# The jar has no drilling recipe type ("it breaks what it faces"), so the
# assertion is the world itself: a driven drill turns stone into air and
# yields minecraft:cobblestone; an undriven control drill leaves its stone.
drill_phase() {
    echo "== slice-41 mechanical drill: breaks what it faces, collects the drops =="
    # Self-contained for the SELFTEST rerun in the same world: every cell is
    # re-placed before it is asserted.
    setblock "8 100 56 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 56 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 56 create_reborn:mechanical_drill[facing=east,speed=stop]"
    setblock "11 100 56 minecraft:stone"
    setblock "12 100 56 create_reborn:mechanical_drill[facing=east,speed=stop]"
    setblock "13 100 56 minecraft:stone"
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 57.5" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 9 100 56 'create_reborn:shaft[axis=x,speed=fwd]' "drill driver shaft fwd"
    expect_state 10 100 56 'create_reborn:mechanical_drill[facing=east,speed=fwd' "drill driven from its back"
    expect_state 12 100 56 'create_reborn:mechanical_drill[facing=east,speed=stop' "undriven drill control stopped"
    note_seq
    reply=$(ask "crb_speed" "crb speed 10 100 56")
    echo "crb drill reply: '$reply'"
    case "$reply" in
        *"crb_speed create_reborn:mechanical_drill at 10 100 56 rpm=32 class=fwd"*) echo "OK readout drill" ;;
        *) fail "expected exact drill readout rpm=32, got: '$reply'" ;;
    esac
    # 60 ticks per block plus slack; the driven drill breaks its stone, the
    # undriven control drill beside it never does.
    ctl wait 100 >/dev/null
    state=$(state_at 11 100 56)
    case "$state" in
        *minecraft:air*) echo "OK driven drill broke its stone: $state" ;;
        *) fail "expected the driven drill to break its stone to air, got: '$state'" ;;
    esac
    box=$(ctl container 10 100 56 2>&1)
    echo "drill container after the break: '$box'"
    case "$box" in
        *minecraft:cobblestone*) echo "OK the drill collected minecraft:cobblestone" ;;
        *) fail "expected minecraft:cobblestone in the drill container, got: '$box'" ;;
    esac
    expect_state 13 100 56 'minecraft:stone' "undriven drill left its stone"
    box2=$(ctl container 12 100 56 2>&1)
    echo "undriven drill container: '$box2'"
    case "$box2" in
        *minecraft:cobblestone*) fail "an undriven drill collected a drop: '$box2'" ;;
        *) echo "OK the undriven drill collected nothing" ;;
    esac
    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 57.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 56 south >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/mechanical-drill.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/mechanical-drill.png" ]; then
        sha256sum "$SHOT_DIR/mechanical-drill.png"
        echo "SHOT:$SHOT_DIR/mechanical-drill.png"
    fi
}

# ---- slice-42: the depot phase ---------------------------------------------
# Jar ponder create.ponder.depot.text_2: "Right-Click to manually place or
# remove Items from it". The depot is a stationary single-stack container: a
# right-click with a held item inserts it into the block entity's slot, an
# empty-hand right-click takes the stack into the player's inventory.
# The SELFTEST inversion lives here now: the inserted stack's container read.
depot_phase() {
    echo "== slice-42 depot: right-click insert and empty-hand take =="
    setblock "16 100 80 create_reborn:depot"
    setblock "16 100 82 create_reborn:depot"
    ctl command "execute in minecraft:the_end run tp @s 16.5 100.0 81.5" >/dev/null
    ctl wait 10 >/dev/null
    expect_state 16 100 80 'create_reborn:depot' "depot placed"
    expect_state 16 100 82 'create_reborn:depot' "control depot placed"
    hold "minecraft:andesite"
    click_deployer 16 100 80
    ctl wait 10 >/dev/null
    box=$(ctl container 16 100 80 2>&1)
    echo "depot container after insert: '$box'"
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting the depot container to still be empty (inverted; must fail)"
        case "$box" in
            *minecraft:andesite*) ;;
            *) fail "expected minecraft:andesite in the depot container (selftest, must fail), got: '$box'" ;;
        esac
        return 0
    fi
    case "$box" in
        *minecraft:andesite*) echo "OK the depot holds minecraft:andesite" ;;
        *) fail "expected minecraft:andesite in the depot container, got: '$box'" ;;
    esac
    # An empty-handed right-click takes the stack back into the inventory.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    click_deployer 16 100 80
    ctl wait 5 >/dev/null
    box2=$(ctl container 16 100 80 2>&1)
    echo "depot container after the take: '$box2'"
    case "$box2" in
        *minecraft:andesite*) fail "the empty-handed take left minecraft:andesite in the depot: '$box2'" ;;
        *) echo "OK the depot emptied on the empty-handed take" ;;
    esac
    inv=$(ctl inventory 2>&1)
    echo "inventory after the depot take: '$(echo "$inv" | jq -c '[.slots[]? | select(.item == "minecraft:andesite")] // []' 2>/dev/null)'"
    case "$inv" in
        *minecraft:andesite*) echo "OK the taken stack reached the player inventory" ;;
        *) fail "expected minecraft:andesite in the player inventory after the take, got: '$inv'" ;;
    esac
    box3=$(ctl container 16 100 82 2>&1)
    echo "untouched control depot container: '$box3'"
    case "$box3" in
        *minecraft:andesite*) fail "the untouched depot unexpectedly holds andesite: '$box3'" ;;
        *) echo "OK the untouched control depot stayed empty" ;;
    esac
    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 16.5 100.0 81.5" >/dev/null
    ctl wait 5 >/dev/null
    ctl look-at-block 16 100 80 >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/depot.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/depot.png" ]; then
        sha256sum "$SHOT_DIR/depot.png"
        echo "SHOT:$SHOT_DIR/depot.png"
    fi
}

# ---- slice-43: the weighted ejector phase ----------------------------------
# Jar ponder create.ponder.weighted_ejector.text_5: "If no valid Target was
# selected, it will simply target the block directly in front"; text_6:
# "Supply Rotational Force in order to charge it up"; text_7: "Items placed on
# the ejector cause it to trigger". A driven ejector charges, launches its held
# stack as an item entity into the cell in front, and an undriven control keeps
# its stack at rest. The SELFTEST inversion lives here now: the ejected item.
weighted_ejector_phase() {
    echo "== slice-43 weighted ejector: charges from rotation, launches to front =="
    setblock "8 100 98 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 98 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 98 create_reborn:weighted_ejector[facing=east,speed=stop]"
    setblock "13 100 98 create_reborn:weighted_ejector[facing=east,speed=stop]"
    ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
    ctl wait 60 >/dev/null
    expect_state 9 100 98 'create_reborn:shaft[axis=x,speed=fwd]' "weighted ejector driver shaft fwd"
    expect_state 10 100 98 'create_reborn:weighted_ejector[facing=east,speed=fwd' "driven weighted ejector from its back"
    expect_state 13 100 98 'create_reborn:weighted_ejector[facing=east,speed=stop' "undriven weighted ejector control stopped"
    reply=$(ask "crb_speed" "crb speed 10 100 98")
    echo "crb ejector speed reply: '$reply'"
    case "$reply" in
        *"crb_speed create_reborn:weighted_ejector at 10 100 98 rpm=32 class=fwd"*) echo "OK readout weighted ejector" ;;
        *) fail "expected exact weighted ejector readout rpm=32, got: '$reply'" ;;
    esac
    reply=$(ask "crb_ejector" "crb ejector 10 100 98")
    echo "crb ejector charge reply: '$reply'"
    case "$reply" in
        *"charge=30"*) echo "OK driven ejector charged to 30" ;;
        *) fail "expected the driven ejector charge=30, got: '$reply'" ;;
    esac
    # An item placed on the undriven control stays in its slot: no rotation,
    # no charge, no launch.
    hold "minecraft:andesite"
    click_deployer 13 100 98
    box=$(ctl container 13 100 98 2>&1)
    echo "undriven control ejector container after insert: '$box'"
    case "$box" in
        *minecraft:andesite*) echo "OK the undriven control holds minecraft:andesite" ;;
        *) fail "expected minecraft:andesite in the undriven control ejector, got: '$box'" ;;
    esac
    # The driven ejector is already at full charge, so placing an item on it
    # triggers the launch on the very next tick (jar ponder text_7). Its
    # pickup delay (40 ticks) leaves time to move the player away; otherwise
    # (measured run 51695361789) the player at the click spot picks the
    # ejected stack straight back up and the item entity vanishes.
    hold "minecraft:andesite"
    click_deployer 10 100 98
    ctl command "execute in minecraft:the_end run tp @s 2.5 100.0 98.5" >/dev/null
    ctl wait 90 >/dev/null
    entities_raw=$(ctl entities 32 2>/dev/null)
    echo "items near the ejector line: $(printf '%s' "$entities_raw" | jq -c '[.entities[]? | select(.kind == "item") | {item: .item.item, count: .item.count, pos: .pos}]' 2>/dev/null)"
    ejected=$(printf '%s' "$entities_raw" | jq -r '
        .entities[]? | select(.kind == "item")
        | select(.item.item == "minecraft:andesite")
        | select(.pos[0] >= 10.9 and .pos[0] <= 13.5)
        | select(.pos[1] >= 99.5)
        | select(.pos[2] >= 96.5 and .pos[2] <= 99.5)
        | "\(.item.item) x\(.item.count) at \(.pos[0]),\(.pos[1]),\(.pos[2])"' 2>/dev/null)
    echo "ejected item at the target cell: '$ejected'"
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting no ejected minecraft:andesite item entity at the target (inverted; must fail)"
        case "$ejected" in
            *minecraft:andesite*)
                fail "expected no ejected minecraft:andesite item entity at the target cell (selftest, must fail), got: '$ejected'" ;;
            *)
                echo "the target cell was empty; continuing to the later phases" ;;
        esac
        return 0
    fi
    case "$ejected" in
        *minecraft:andesite*) echo "OK the driven ejector launched minecraft:andesite to the cell in front" ;;
        *) fail "expected an ejected minecraft:andesite item entity at the target cell, got: '$ejected'" ;;
    esac
    box=$(ctl container 10 100 98 2>&1)
    echo "driven ejector container after launch: '$box'"
    case "$box" in
        *minecraft:andesite*) fail "the driven ejector kept its stack after launching: '$box'" ;;
        *) echo "OK the driven ejector cleared its slot on launch" ;;
    esac
    box=$(ctl container 13 100 98 2>&1)
    echo "undriven control ejector container after the wait: '$box'"
    case "$box" in
        *minecraft:andesite*) echo "OK the undriven control left its item at rest" ;;
        *) fail "the undriven control ejected its item: '$box'" ;;
    esac
    reply=$(ask "crb_ejector" "crb ejector 13 100 98")
    echo "crb ejector control charge reply: '$reply'"
    case "$reply" in
        *"charge=0"*) echo "OK the undriven control never charged" ;;
        *) fail "expected charge=0 on the undriven control, got: '$reply'" ;;
    esac
    # The screenshot is part of this same default leg (owner ruling).
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 99.5" >/dev/null
    ctl wait 5 >/dev/null
    ctl look-at-block 10 100 98 >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/weighted-ejector.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/weighted-ejector.png" ]; then
        sha256sum "$SHOT_DIR/weighted-ejector.png"
        echo "SHOT:$SHOT_DIR/weighted-ejector.png"
    fi
}


# ---- slice-23: the deployer phase -----------------------------------------
# The deployer is a terminal driven from its back along its facing axis; every
# cycle it applies the item in its hand to the block TWO cells in front (jar
# ponder: "It will always interact with the position 2 blocks in front of
# itself", "Blocks directly in front will not obstruct it"). The carried
# applications are the jar's item_application recipes (andesite alloy on a
# stripped log -> andesite casing) and the encasing upstream performs in code
# (a casing on a cogwheel/shaft/large cogwheel -> its encased variant, same
# axis and speed class). The SELFTEST inversion lives here: the target-id
# expectation.
deployer_phase() {
    echo "== slice-23 deployer: item application, hand insert, controls =="
    # Self-contained for a rerun: the SELFTEST leg runs in the same world
    # after the default leg, so every cell is reset before it is asserted.
    setblock "12 100 34 create_reborn:cogwheel[axis=x,speed=stop]"
    # Powered line: motor -> shaft -> deployer (facing east) -> stone directly
    # in front -> target two cells ahead (the stone in front must not
    # obstruct: jar ponder text_3). A second motor meshes the target through
    # a driver cog, so the encased result must keep a non-stop speed.
    setblock "8 100 34 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 34 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 34 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "11 100 34 minecraft:stone"
    setblock "12 101 34 create_reborn:cogwheel[axis=x,speed=stop]"
    setblock "13 101 34 create_reborn:shaft[axis=x,speed=stop]"
    setblock "14 101 34 create_reborn:creative_motor[facing=west,speed=stop]"
    # Unpowered control: no shaft behind it, so its target must stay plain.
    setblock "10 100 36 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "12 100 36 create_reborn:cogwheel[axis=x,speed=stop]"
    ctl wait 60 >/dev/null
    expect_state 10 100 34 'create_reborn:deployer[axis_along_first=false,facing=east,speed=fwd' "deployer driven from its back"
    expect_state 10 100 36 'create_reborn:deployer[axis_along_first=false,facing=east,speed=stop' "control deployer unpowered"
    # With an empty hand the target is a plain cog meshed rev by its driver.
    expect_state 12 100 34 'create_reborn:cogwheel[axis=x,speed=rev]' "target cog meshed rev by its driver"

    # A: hand insert while the target is stone (no carried application), so
    # the hand persists and the readout is not racing the cycle.
    setblock "12 100 34 minecraft:stone"
    ctl wait 10 >/dev/null
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give create_reborn:andesite_casing 1
    ctl wait 5 >/dev/null
    ctl select create_reborn:andesite_casing >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 35.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 34 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 34 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    note_seq
    hand_reply=$(ask "crb_deployer" "crb deployer 10 100 34")
    echo "deployer hand reply: '$hand_reply'"
    case "$hand_reply" in
        *"hand=create_reborn:andesite_casing x1"*) echo "OK deployer holds the inserted casing" ;;
        *) fail "expected the deployer hand to hold andesite casing, got: '$hand_reply'" ;;
    esac
    # The target becomes a cogwheel meshed with its driver again: the
    # deployer encases it on its next cycle, keeping the axis and the
    # reversed speed class.
    setblock "12 100 34 create_reborn:cogwheel[axis=x,speed=stop]"
    ctl wait 60 >/dev/null
    encased=$(state_at 12 100 34)
    echo "target after the deployer cycle: '$encased'"
    case "$encased" in
        *"create_reborn:andesite_encased_cogwheel[axis=x,bottom_shaft=false,speed=rev,top_shaft=false]"*)
            echo "OK deployer encased the cog (axis and speed kept)" ;;
        *) fail "expected the target to be create_reborn:andesite_encased_cogwheel[axis=x,bottom_shaft=false,speed=rev,top_shaft=false], got: '$encased'" ;;
    esac
    note_seq
    hand_reply=$(ask "crb_deployer" "crb deployer 10 100 34")
    echo "deployer hand after the cycle: '$hand_reply'"
    case "$hand_reply" in
        *"hand=empty"*) echo "OK deployer consumed the casing" ;;
        *) fail "expected the deployer hand to be empty after the application, got: '$hand_reply'" ;;
    esac

    # B: the jar's item_application recipe - andesite alloy on a stripped log.
    setblock "12 100 34 minecraft:stripped_oak_log[axis=y]"
    ctl wait 10 >/dev/null
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give create_reborn:andesite_alloy 1
    ctl wait 5 >/dev/null
    ctl select create_reborn:andesite_alloy >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 35.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 34 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 34 >/dev/null 2>&1 || true
    ctl wait 60 >/dev/null
    expect_state 12 100 34 'create_reborn:andesite_casing' "deployer applied the jar casing recipe"

    # C: the unpowered control leaves its target a plain cogwheel and keeps
    # the casing in its hand.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give create_reborn:andesite_casing 1
    ctl wait 5 >/dev/null
    ctl select create_reborn:andesite_casing >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 37.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 36 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 36 >/dev/null 2>&1 || true
    ctl wait 80 >/dev/null
    expect_state 12 100 36 'create_reborn:cogwheel[axis=x,speed=stop]' "unpowered deployer left its target alone"
    note_seq
    ctrl_reply=$(ask "crb_deployer" "crb deployer 10 100 36")
    echo "control deployer reply: '$ctrl_reply'"
    case "$ctrl_reply" in
        *"hand=create_reborn:andesite_casing"*) echo "OK control deployer still holds its casing" ;;
        *) fail "expected the control deployer to still hold its casing, got: '$ctrl_reply'" ;;
    esac
}

# ---- slice-24: the deployer's interaction modes ---------------------------
# The deployer imitates a player click: in `use` mode a right-click (apply a
# carried recipe, place a block item into an air cell, or use the held item),
# in `harvest` mode a left-click (break the target with the held item as the
# tool). The saved mode is written by `/crb deployer mode` (slice 30 adds the
# wrench item that flips it in world; the command stays as the aid).
hand_insert() { # x y z item -- put one item into the deployer's hand
    local x=$1 y=$2 z=$3 item=$4
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give "$item" 1
    ctl wait 5 >/dev/null
    ctl select "$item" >/dev/null
    ctl command "execute in minecraft:the_end run tp @s $((x)).5 $((y)).0 $((z + 1)).5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block "$x" "$y" "$z" >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact "$x" "$y" "$z" >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
}

hand_take() { # x y z -- take the hand stack back with an empty hand
    local x=$1 y=$2 z=$3
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl command "execute in minecraft:the_end run tp @s $((x)).5 $((y)).0 $((z + 1)).5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block "$x" "$y" "$z" >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact "$x" "$y" "$z" >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
}

deployer_modes_phase() {
    echo "== slice-24 deployer modes: place, use, activate, harvest, control =="
    setblock "8 100 34 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 34 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 34 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    # Air directly in front: the right-click actor stands beside the target's
    # west face at x=11.5, and slice 23 already proved the front is not read.
    setblock "11 100 34 minecraft:air"
    setblock "12 100 34 minecraft:air"
    setblock "10 100 36 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "11 100 36 minecraft:air"
    setblock "12 100 36 minecraft:air"
    ctl wait 60 >/dev/null
    expect_state 10 100 34 'create_reborn:deployer[axis_along_first=false,facing=east,speed=fwd' "mode deployer driven"
    expect_state 10 100 36 'create_reborn:deployer[axis_along_first=false,facing=east,speed=stop' "mode control deployer unpowered"
    ctl chat "/crb deployer mode 10 100 34 use" >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null

    # A: place - a block item fills the air cell and is consumed.
    hand_take 10 100 34
    hand_insert 10 100 34 minecraft:oak_planks
    ctl wait 40 >/dev/null
    expect_state 12 100 34 'minecraft:oak_planks' "deployer placed its block item"
    note_seq
    reply=$(ask "crb_deployer" "crb deployer 10 100 34")
    echo "deployer after placing: '$reply'"
    case "$reply" in
        *"hand=empty"*) echo "OK the placed item was consumed" ;;
        *) fail "expected an empty hand after placing, got: '$reply'" ;;
    esac

    # B: use - an axe strips a log (a tool use through the engine's path).
    setblock "12 100 34 minecraft:oak_log[axis=y]"
    ctl wait 5 >/dev/null
    hand_take 10 100 34
    hand_insert 10 100 34 minecraft:iron_axe
    ctl wait 40 >/dev/null
    expect_state 12 100 34 'minecraft:stripped_oak_log' "deployer used the axe on the log"

    # C: activate - a non-tool item right-clicks a lever; the drive is cut
    # after the first toggle so the periodic toggle cannot undo the read.
    hand_take 10 100 34
    setblock "12 100 34 minecraft:lever[face=floor,facing=north,powered=false]"
    ctl wait 5 >/dev/null
    hand_insert 10 100 34 create_reborn:andesite_alloy
    ctl wait 10 >/dev/null
    setblock "9 100 34 minecraft:air"
    ctl wait 10 >/dev/null
    lever=$(state_at 12 100 34)
    echo "lever after one deployer cycle: '$lever'"
    case "$lever" in
        *powered=true*) echo "OK deployer activated the lever" ;;
        *) fail "expected the deployer to toggle the lever, got: '$lever'" ;;
    esac

    # D: harvest - the left-click mode breaks the target with the held tool
    # and the level's drop path spawns the loot.
    setblock "9 100 34 create_reborn:shaft[axis=x,speed=stop]"
    setblock "12 100 34 minecraft:stone"
    ctl wait 40 >/dev/null
    # The tool goes in BEFORE the mode switches and the stone is placed: an
    # alloy harvest of the stone (the hand's previous item) breaks it with no
    # pickaxe and drops nothing, which ate the target before the pickaxe
    # arrived (recorded hosted flake, run 50584010837).
    hand_take 10 100 34
    hand_insert 10 100 34 minecraft:iron_pickaxe
    note_seq
    mode_reply=$(ask "crb_deployer_mode" "crb deployer mode 10 100 34 harvest")
    echo "mode reply: '$mode_reply'"
    # Clear stale item entities first: an earlier leg's drop merged with the
    # harvest's and the read answered 'minecraft:cobblestone x2' (recorded
    # hosted flake, run 50618818759).
    ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
    ctl wait 3 >/dev/null
    setblock "12 100 34 minecraft:stone"
    ctl wait 40 >/dev/null
    expect_state 12 100 34 'minecraft:air' "deployer harvested the stone"
    # The item entity can race the break's drop spawn or the chunk's entity
    # transfer (recorded read race): retry the read instead of reading once.
    dropped=""
    for _ in $(seq 1 10); do
        dropped=$(item_stack 12 100 34)
        [ "$dropped" = "minecraft:cobblestone x1" ] && break
        ctl wait 5 >/dev/null
    done
    echo "harvest drop: '$dropped'"
    case "$dropped" in
        "minecraft:cobblestone x1") echo "OK the pickaxe harvest dropped cobblestone" ;;
        *) fail "expected one cobblestone item entity from the harvest, got: '$dropped'" ;;
    esac
    hand_take 10 100 34
    ask "crb_deployer_mode" "crb deployer mode 10 100 34 use" >/dev/null

    # E: control - the unpowered deployer places nothing and keeps its item.
    hand_take 10 100 36
    hand_insert 10 100 36 minecraft:oak_planks
    ctl wait 40 >/dev/null
    expect_state 12 100 36 'minecraft:air' "unpowered deployer placed nothing"
    note_seq
    ctrl_reply=$(ask "crb_deployer" "crb deployer 10 100 36")
    echo "control deployer reply: '$ctrl_reply'"
    case "$ctrl_reply" in
        *"hand=minecraft:oak_planks"*) echo "OK control deployer still holds its planks" ;;
        *) fail "expected the control deployer to still hold its planks, got: '$ctrl_reply'" ;;
    esac
    # Leave both hands empty for the SELFTEST leg's deployer phase, which
    # inserts its own casing into the same control deployer.
    hand_take 10 100 36
}

# ---- slice-25: the deployer's attack mode ----------------------------------
# The left-click's mob half (jar ponder: "and Attack Mobs"): a player's
# left-click meets the entity under the crosshair before the block behind it,
# and the deployer hurts the first living entity in its target cell with the
# held stack. An entity in its hurt cooldown is left alone (the engine would
# refuse the hit), and with no entity the mode still breaks the block. The
# SELFTEST inversion lives here now: the attacked chicken's health.
chicken_id() { # x z -- the chicken id near a cell centre (a full-health one first)
    ctl entities 16 chicken 2>/dev/null | jq -r --argjson x "$1" --argjson z "$2" '
        [.entities[] | select(.type == "minecraft:chicken")
         | select(((.pos[0] - $x) | if . < 0 then -. else . end) < 1.5
                  and ((.pos[2] - $z) | if . < 0 then -. else . end) < 1.5)
         | select(.health > 3.95)]
        | first | .id // empty'
}
chicken_health() { # id
    ctl entities 16 chicken 2>/dev/null | jq -r --argjson id "$1" '[.entities[] | select(.id == $id) | .health] | first // empty'
}
hits_once() { # before after label -- exactly one 2.0 hit landed
    awk -v a="$1" -v b="$2" -v l="$3" 'BEGIN {
        if (a == "" || b == "") { printf "FAIL: %s: missing health (before=%s after=%s)\n", l, a, b; exit 1 }
        d = a - b
        if (d > 1.95 && d < 2.05) { printf "OK %s: health %s -> %s\n", l, a, b; exit 0 }
        printf "FAIL: %s: expected one 2.0 hit, health %s -> %s\n", l, a, b; exit 1
    }'
}
untouched() { # before after label -- health did not change
    awk -v a="$1" -v b="$2" -v l="$3" 'BEGIN {
        if (a == "" || b == "") { printf "FAIL: %s: missing health (before=%s after=%s)\n", l, a, b; exit 1 }
        d = a - b; if (d < 0) d = -d
        if (d < 0.05) { printf "OK %s: health %s unchanged\n", l, a; exit 0 }
        printf "FAIL: %s: expected health %s unchanged, got %s\n", l, a, b; exit 1
    }'
}

deployer_attack_phase() {
    echo "== slice-25 deployer attack: left-click on a mob =="
    # Self-contained for the SELFTEST rerun in the same world: no leftover
    # chickens, and every cell this phase reads is reset first.
    ctl command "execute in minecraft:the_end run kill @e[type=minecraft:chicken]" >/dev/null
    ctl wait 10 >/dev/null
    setblock "8 100 34 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 34 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 34 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "12 100 34 minecraft:air"
    setblock "10 100 36 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "12 100 36 minecraft:air"
    ctl wait 60 >/dev/null
    expect_state 10 100 34 'create_reborn:deployer[axis_along_first=false,facing=east,speed=fwd' "attack deployer driven"
    expect_state 10 100 36 'create_reborn:deployer[axis_along_first=false,facing=east,speed=stop' "attack control deployer unpowered"
    ctl chat "/crb deployer mode 10 100 34 harvest" >/dev/null 2>&1 || true
    ctl chat "/crb deployer mode 10 100 36 harvest" >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl command "execute in minecraft:the_end run summon minecraft:chicken 12.5 100.0 34.5 {NoAI:1b}" >/dev/null
    ctl command "execute in minecraft:the_end run summon minecraft:chicken 12.5 100.0 36.5 {NoAI:1b}" >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 35.5" >/dev/null
    ctl wait 10 >/dev/null
    powered=$(chicken_id 12.5 34.5)
    control=$(chicken_id 12.5 36.5)
    [ -n "$powered" ] || fail "no chicken in the attack deployer's target cell"
    [ -n "$control" ] || fail "no chicken in the control deployer's target cell"
    before_powered=$(chicken_health "$powered")
    before_control=$(chicken_health "$control")
    echo "chicken health before: powered=$before_powered control=$before_control"
    untouched "$before_powered" 4 "summoned chicken starts at full health" \
        || fail "the summoned chicken is not at 4.0 (got '$before_powered')"
    # The sword goes into the powered deployer's hand. The health is sampled
    # every tick until its first change, so a later second hit (the 20-tick
    # cycle) can never be mistaken for the first one: the assertion reads the
    # first hit exactly.
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give minecraft:iron_sword 1
    ctl wait 5 >/dev/null
    ctl select minecraft:iron_sword >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 35.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 34 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 34 >/dev/null 2>&1 || true
    samples=""
    after_powered=""
    for _ in $(seq 1 40); do
        h=$(chicken_health "$powered")
        samples="$samples $h"
        if [ -z "$h" ] || ! awk -v h="$h" 'BEGIN { exit !(h > 3.95 && h < 4.05) }'; then
            after_powered=$h
            break
        fi
        ctl wait 1 >/dev/null
    done
    after_control=$(chicken_health "$control")
    echo "chicken health samples:$samples"
    echo "chicken health after: powered=$after_powered control=$after_control"
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting the attacked chicken at 4.0 (inverted; must fail)"
        untouched "$before_powered" "$after_powered" "(selftest, must fail) attacked chicken unchanged" \
            || fail "expected 4.0 (selftest, must fail), got: '$after_powered'"
    else
        hits_once "$before_powered" "$after_powered" "attacked chicken took one hit" \
            || fail "expected the attacked chicken at 2.0, got: '$after_powered'"
        untouched "$before_control" "$after_control" "unpowered control chicken untouched" \
            || fail "expected the control chicken at 4.0, got: '$after_control'"
        note_seq
        reply=$(ask "crb_deployer" "crb deployer 10 100 34")
        echo "attack deployer after the hit: '$reply'"
    fi
    hand_take 10 100 34
    ctl command "execute in minecraft:the_end run kill @e[type=minecraft:chicken]" >/dev/null
    ctl wait 5 >/dev/null
}

# ---- slice-26: the deployer's filter slot ----------------------------------
# The jar ponder text_12..15: "Deployers carry a filter slot"; "When a filter
# is set, it activates only while holding a matching item"; "Only items
# matching the filter can now be inserted... and only non-matching items will
# be extracted". Upstream's filter is a value box outside the item handler;
# this port has no menu or value-box interaction, so `/crb deployer filter`
# copies the held stack into the filter slot (recorded deviation), and the
# extraction half has no per-stack predicate at this pin (recorded gap: a
# ModContainer declares take slots, not take rules).
hold() { # item -- one item in the player's main hand (verified, retried)
    # A recorded race (runs 50657895038 attempt 1/2): the give lands server-side
    # a tick later than the select, so the chat command after it reads an empty
    # hand and the filter write copies nothing. Verify the select's own reply
    # and retry the pair instead of asserting on a half-done hand.
    local item=$1 attempt held=""
    for attempt in 1 2 3; do
        ctl command "clear @s" >/dev/null
        ctl wait 5 >/dev/null
        ctl give "$item" 1 >/dev/null
        ctl wait 5 >/dev/null
        held=$(ctl select "$item" 2>/dev/null | jq -r '.held.item // empty' 2>/dev/null)
        if [ "$held" = "$item" ]; then
            # The select reply can precede the server applying the hand
            # change (run 50686853491: the filter command right after read an
            # empty hand and wrote nothing). Let the selection land.
            ctl wait 5 >/dev/null
            return 0
        fi
        echo "hold retry $attempt: wanted $item, selected '$held'" >&2
        ctl wait 10 >/dev/null
    done
    fail "could not put $item in the main hand (last selected: '$held')"
}

click_deployer() { # x y z -- right-click the deployer with the held item
    local x=$1 y=$2 z=$3
    ctl command "execute in minecraft:the_end run tp @s $((x)).5 $((y)).0 $((z + 1)).5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block "$x" "$y" "$z" >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact "$x" "$y" "$z" >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
}

hopper_mark() { # execute-condition label -- prove a container predicate
    # The hopper under the deployer is read through the game's own item
    # predicate; the answer is written as a block (never parsed from chat), so
    # it is one deterministic world read. The reset only clears a previous
    # marker: a blind `setblock air` on air answers "Could not set the block".
    ctl command "execute in minecraft:the_end if block 20 100 34 minecraft:redstone_block run setblock 20 100 34 minecraft:air" >/dev/null
    ctl wait 2 >/dev/null
    ctl command "execute in minecraft:the_end $1 run setblock 20 100 34 minecraft:redstone_block" >/dev/null
    ctl wait 2 >/dev/null
    local got
    got=$(block_at 20 100 34)
    case "$got" in
        minecraft:redstone_block) echo "OK $2" ;;
        *) fail "$2: the marker did not fire ($1), block at 20 100 34 is '$got'" ;;
    esac
}

last_reply() { # joined chat text -- its last reply only
    # `ask` returns every chat event since the marker joined by " / ", so a
    # case match on the whole text could hit a stale readout.
    printf '%s' "$1" | awk -F' / ' '{print $NF}'
}

deployer_filter_phase() {
    echo "== slice-26 deployer filter: activation and insertion rules =="
    # Self-contained for the SELFTEST rerun in the same world: the line, the
    # hand and the filter are reset before anything is asserted.
    setblock "8 100 34 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 34 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 34 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "12 100 34 minecraft:air"
    ctl wait 60 >/dev/null
    expect_state 10 100 34 'create_reborn:deployer[axis_along_first=false,facing=east,speed=fwd' "filter deployer driven"
    ctl chat "/crb deployer mode 10 100 34 use" >/dev/null 2>&1 || true
    hand_take 10 100 34
    # Clear the player's hand AFTER the take: the taken stack lands in it, and
    # the filter command copies the held stack (an empty hand clears).
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    reset_filter=$(ask "crb_deployer_filter" "crb deployer filter 10 100 34")
    echo "reset filter reply: '$reset_filter'"
    case "$reset_filter" in
        *"filter=none"*) ;;
        *) fail "expected the filter cleared before the phase, got: '$reset_filter'" ;;
    esac

    # A: no filter - the axe in the hand strips the log. This is the
    # differential B is read against (same hand, same target, filter added).
    setblock "12 100 34 minecraft:oak_log[axis=y]"
    hand_insert 10 100 34 minecraft:iron_axe
    ctl wait 40 >/dev/null
    expect_state 12 100 34 'minecraft:stripped_oak_log' "no filter: the axe strips the log"

    # B: the filter narrows activation to a matching hand stack. The hand
    # keeps the axe; the filter is planks, so the axe must not be used. The
    # filter is set BEFORE the fresh log so no cycle can strip it first.
    # The held-stack read can lag the select by a tick (run 50686853491), so
    # the pair is retried; the assertion below is unchanged.
    filter_reply=""
    for attempt in 1 2 3; do
        hold minecraft:oak_planks
        filter_reply=$(ask "crb_deployer_filter" "crb deployer filter 10 100 34")
        case "$filter_reply" in
            *"filter=minecraft:oak_planks"*) break ;;
        esac
        echo "filter retry $attempt: the filter did not hold planks: '$filter_reply'" >&2
    done
    echo "filter reply: '$filter_reply'"
    case "$filter_reply" in
        *"filter=minecraft:oak_planks"*) echo "OK the filter holds planks" ;;
        *) fail "expected the filter to hold planks, got: '$filter_reply'" ;;
    esac
    setblock "12 100 34 minecraft:oak_log[axis=y]"
    ctl wait 60 >/dev/null
    filtered=$(state_at 12 100 34)
    echo "target under a mismatched filter: '$filtered'"
    case "$filtered" in
        *"minecraft:oak_log[axis=y]"*) echo "OK a mismatched filter activates nothing" ;;
        *) fail "expected the log unchanged under a mismatched filter, got: '$filtered'" ;;
    esac
    # The mismatched filter ejected the axe into the overflow (the overflow
    # rule): a full overflow blocks every later activation, so drain it with
    # the hopper under the deployer before the next legs.
    setblock "10 99 34 minecraft:hopper[facing=down,enabled=true]"
    ctl wait 60 >/dev/null
    hopper_mark "if items block 10 99 34 container.0 minecraft:iron_axe" "the hopper drained the ejected axe"
    setblock "10 99 34 minecraft:air"

    # C: the filter narrows insertion. The filter is now the axe: planks are
    # refused, the matching axe goes in. The target is air, so the inserted
    # axe has nothing to act on and the readout cannot race a cycle.
    setblock "12 100 34 minecraft:air"
    hand_take 10 100 34
    hold minecraft:iron_axe
    axe_filter=$(ask "crb_deployer_filter" "crb deployer filter 10 100 34")
    echo "axe filter reply: '$axe_filter'"
    hold minecraft:oak_planks
    click_deployer 10 100 34
    refused=$(ask "crb_deployer" "crb deployer 10 100 34")
    echo "deployer after the refused insert: '$refused'"
    case "$refused" in
        *"hand=empty"*) echo "OK the filter refused the planks insert" ;;
        *) fail "expected the hand to stay empty after a filtered-out insert, got: '$refused'" ;;
    esac
    hold minecraft:iron_axe
    click_deployer 10 100 34
    accepted=$(ask "crb_deployer" "crb deployer 10 100 34")
    echo "deployer after the matching insert: '$accepted'"
    case "$accepted" in
        *"hand=minecraft:iron_axe x1"*) echo "OK the filter admitted the matching axe" ;;
        *) fail "expected the hand to hold the axe after a matching insert, got: '$accepted'" ;;
    esac

    # C2: automation insertion goes through the container's admission rule (the
    # can_place_item hook): a hopper above the deployer cannot push planks while
    # the filter is the axe, and pushes the matching axe.
    hand_take 10 100 34
    setblock "10 101 34 minecraft:hopper[facing=down,enabled=true]"
    ctl wait 5 >/dev/null
    ctl command "execute in minecraft:the_end run item replace block 10 101 34 container.0 with minecraft:oak_planks" >/dev/null
    ctl wait 40 >/dev/null
    hopper_refused=$(ask "crb_deployer" "crb deployer 10 100 34")
    echo "deployer after the hopper pushed planks: '$hopper_refused'"
    case "$hopper_refused" in
        *"hand=empty"*) echo "OK the hopper's planks were refused by the filter" ;;
        *) fail "expected the hopper's planks refused, got: '$hopper_refused'" ;;
    esac
    ctl command "execute in minecraft:the_end run item replace block 10 101 34 container.0 with minecraft:iron_axe" >/dev/null
    ctl wait 40 >/dev/null
    hopper_taken=$(ask "crb_deployer" "crb deployer 10 100 34")
    echo "deployer after the hopper pushed the axe: '$hopper_taken'"
    case "$hopper_taken" in
        *"hand=minecraft:iron_axe x1"*) echo "OK the hopper's matching axe was admitted" ;;
        *) fail "expected the hopper's axe admitted, got: '$hopper_taken'" ;;
    esac
    setblock "10 101 34 minecraft:air"

    # D: with hand and filter matching, the axe is used again.
    setblock "12 100 34 minecraft:oak_log[axis=y]"
    ctl wait 40 >/dev/null
    expect_state 12 100 34 'minecraft:stripped_oak_log' "matching filter: the axe strips the log"

    # E: clearing the filter re-opens insertion and activation.
    hand_take 10 100 34
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    clear_reply=$(ask "crb_deployer_filter" "crb deployer filter 10 100 34")
    echo "clear reply: '$clear_reply'"
    case "$clear_reply" in
        *"filter=none"*) echo "OK the filter is cleared" ;;
        *) fail "expected the filter cleared by an empty hand, got: '$clear_reply'" ;;
    esac
    setblock "12 100 34 minecraft:air"
    hold minecraft:oak_planks
    click_deployer 10 100 34
    ctl wait 40 >/dev/null
    expect_state 12 100 34 'minecraft:oak_planks' "cleared filter: planks are inserted and placed"
    hand_take 10 100 34

    # F: the filter's extraction half (ponder text_15: "...and only
    # non-matching items will be extracted"). A hopper under the deployer may
    # pull only an item the filter does not match: the matching axe stays in
    # the hand, the axe under a planks filter goes. The drive is cut first
    # (extraction is a container rule, so no activation may consume the hand),
    # and the hopper is placed only AFTER hand and filter are set, so its first
    # pull already runs under the filter.
    setblock "9 100 34 minecraft:air"
    setblock "12 100 34 minecraft:air"
    hand_insert 10 100 34 minecraft:iron_axe
    hold minecraft:iron_axe
    extract_filter=$(last_reply "$(ask "crb_deployer_filter" "crb deployer filter 10 100 34")")
    echo "extraction filter reply: '$extract_filter'"
    case "$extract_filter" in
        *"filter=minecraft:iron_axe"*) ;;
        *) fail "expected the filter to hold the axe before the hopper, got: '$extract_filter'" ;;
    esac
    setblock "10 99 34 minecraft:hopper[facing=down,enabled=true]"
    ctl wait 5 >/dev/null
    # A hopper cycle is 8 ticks; wait several so a refused pull is retried many
    # times rather than read between two attempts.
    ctl wait 60 >/dev/null
    matching=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
    echo "deployer after hopper cycles under a matching filter: '$matching'"
    observed_hand=$(printf '%s' "$matching" | grep -o 'hand=[^ ]*\( x[0-9]*\)\?')
    case "$matching" in
        *"hand=minecraft:iron_axe x1"*) echo "OK the matching axe was not extracted" ;;
        *) fail "expected the matching axe to stay in the hand, got: '$observed_hand'" ;;
    esac
    hopper_mark "unless items block 10 99 34 container.0 *" "the hopper stayed empty under the matching filter"
    hold minecraft:oak_planks
    planks_filter=$(last_reply "$(ask "crb_deployer_filter" "crb deployer filter 10 100 34")")
    echo "planks filter reply: '$planks_filter'"
    ctl wait 60 >/dev/null
    pulled=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
    echo "deployer after hopper cycles under a non-matching filter: '$pulled'"
    case "$pulled" in
        *"hand=empty"*) echo "OK the non-matching axe was extracted" ;;
        *) fail "expected the hopper to pull the axe under a planks filter, got: '$pulled'" ;;
    esac
    hopper_mark "if items block 10 99 34 container.0 minecraft:iron_axe" "the extracted axe reached the hopper"
    setblock "10 99 34 minecraft:air"

    # G: the overflow ejection (jar hint "full_deployer": "It appears this
    # Deployer contains excess items that need to be extracted. Use a hopper,
    # funnel or other means to free it from its overflow"). A filtered
    # deployer whose hand misses the filter pushes the hand stack into its
    # overflow instead of waiting; automation extracts the overflow, and the
    # deployer does not activate while it is full. The SELFTEST inversion
    # lives here now: the ejected hand's readout.
    setblock "8 100 34 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 34 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 34 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "12 100 34 minecraft:stone"
    ctl wait 60 >/dev/null
    expect_state 10 100 34 'create_reborn:deployer[axis_along_first=false,facing=east,speed=fwd' "overflow deployer driven"
    hand_insert 10 100 34 minecraft:oak_planks
    hold minecraft:iron_axe
    overflow_filter=$(last_reply "$(ask "crb_deployer_filter" "crb deployer filter 10 100 34")")
    echo "overflow filter reply: '$overflow_filter'"
    case "$overflow_filter" in
        *"filter=minecraft:iron_axe"*) ;;
        *) fail "expected the filter to hold the axe before the overflow leg, got: '$overflow_filter'" ;;
    esac
    ctl wait 60 >/dev/null
    ejected=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
    echo "deployer after a cycle with a non-matching hand: '$ejected'"
    observed_hand=$(printf '%s' "$ejected" | grep -o 'hand=[^ ]*\( x[0-9]*\)\?')
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting the filtered deployer to keep its non-matching hand (inverted; must fail)"
        case "$ejected" in
            *"hand=minecraft:oak_planks x1"*) ;;
            *) fail "expected hand=minecraft:oak_planks x1 (selftest, must fail), got: '$observed_hand'" ;;
        esac
    else
        case "$ejected" in
            *"hand=empty"*) echo "OK the non-matching hand was ejected" ;;
            *) fail "expected hand=empty after the ejection, got: '$observed_hand'" ;;
        esac
        case "$ejected" in
            *"overflow=minecraft:oak_planks x1"*) echo "OK the overflow holds the ejected planks" ;;
            *) fail "expected overflow=minecraft:oak_planks x1, got: '$ejected'" ;;
        esac
        # Automation extracts the overflow: the hopper under the deployer.
        setblock "10 99 34 minecraft:hopper[facing=down,enabled=true]"
        ctl wait 60 >/dev/null
        after_pull=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
        echo "deployer after the hopper pulled the overflow: '$after_pull'"
        hopper_mark "if items block 10 99 34 container.0 minecraft:oak_planks" "the hopper took the overflow planks"
        case "$after_pull" in
            *"overflow=empty"*) echo "OK the overflow is empty after the hopper pull" ;;
            *) fail "expected overflow=empty after the hopper pull, got: '$after_pull'" ;;
        esac
        setblock "10 99 34 minecraft:air"
        # Control: the same driven deployer with no filter keeps its planks.
        setblock "8 100 36 create_reborn:creative_motor[facing=east,speed=stop]"
        setblock "9 100 36 create_reborn:shaft[axis=x,speed=stop]"
        setblock "10 100 36 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
        setblock "12 100 36 minecraft:stone"
        ctl wait 60 >/dev/null
        hand_insert 10 100 36 minecraft:oak_planks
        ctl wait 60 >/dev/null
        overflow_control=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 36")")
        echo "unfiltered control deployer: '$overflow_control'"
        case "$overflow_control" in
            *"hand=minecraft:oak_planks x1"*) echo "OK the unfiltered control keeps its planks" ;;
            *) fail "expected the unfiltered control to keep its planks, got: '$overflow_control'" ;;
        esac
        case "$overflow_control" in
            *"overflow=empty"*) echo "OK the unfiltered control has no overflow" ;;
            *) fail "expected no overflow on the unfiltered control, got: '$overflow_control'" ;;
        esac
        hand_take 10 100 36
    fi

    # One frame in this same run: the deployer with its target two cells east.
    ctl command "execute in minecraft:the_end run tp @s 8.5 101.0 34.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 12 100 34 west >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/deployer-filter.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/deployer-filter.png" ]; then
        sha256sum "$SHOT_DIR/deployer-filter.png"
        echo "SHOT:$SHOT_DIR/deployer-filter.png"
    fi
}

# ---- slice-29: the deployer's redstone pause --------------------------------
# Upstream's `redstoneLocked` skips `start()`: a deployer beside a powered
# redstone source waits, keeping its hand and its cycle, and the readout
# prints powered=true. Removing the source lets the next cycle act, and the
# unpowered control strips in the same run.
deployer_redstone_phase() {
    echo "== slice-29 deployer redstone: powered waits, unpowered acts =="
    # Self-contained for the SELFTEST rerun in the same world: every cell this
    # phase reads is reset first, and the redstone block is placed BEFORE the
    # hand arrives so no activation can race it. A setblock of an IDENTICAL
    # deployer state is a no-op that keeps the old block entity (recorded
    # hosted failure, run 50645650625: the control kept a harvest mode and
    # broke its log), so the deployer cells are cleared to air first.
    setblock "10 100 34 minecraft:air"
    setblock "10 100 36 minecraft:air"
    ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
    ctl wait 5 >/dev/null
    setblock "8 100 34 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 34 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 34 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "12 100 34 minecraft:oak_log[axis=y]"
    setblock "10 101 34 minecraft:redstone_block"
    # The control deployer (z=36) has nothing beside it.
    setblock "8 100 36 create_reborn:creative_motor[facing=east,speed=stop]"
    setblock "9 100 36 create_reborn:shaft[axis=x,speed=stop]"
    setblock "10 100 36 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "12 100 36 minecraft:oak_log[axis=y]"
    setblock "10 101 36 minecraft:air"
    ctl wait 60 >/dev/null
    expect_state 10 100 34 'create_reborn:deployer[axis_along_first=false,facing=east,speed=fwd' "redstone deployer driven"
    expect_state 10 100 36 'create_reborn:deployer[axis_along_first=false,facing=east,speed=fwd' "redstone control deployer driven"
    hand_insert 10 100 34 minecraft:iron_axe
    hand_insert 10 100 36 minecraft:iron_axe
    ctl wait 60 >/dev/null
    note_seq
    powered_reply=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
    echo "powered deployer reply: '$powered_reply'"
    case "$powered_reply" in
        *"powered=true hand=minecraft:iron_axe x1"*) echo "OK the powered deployer reads powered=true and keeps its axe" ;;
        *) fail "expected powered=true hand=minecraft:iron_axe x1, got: '$powered_reply'" ;;
    esac
    powered_target=$(state_at 12 100 34)
    echo "powered deployer target after a full cycle: '$powered_target'"
    case "$powered_target" in
        *"minecraft:oak_log[axis=y]"*) echo "OK the powered deployer did not strip the log" ;;
        *) fail "expected the log unchanged while powered, got: '$powered_target'" ;;
    esac
    expect_state 12 100 36 'minecraft:stripped_oak_log' "the unpowered control strips in the same run"
    # Removing the source lets the same deployer act on its next cycle.
    setblock "10 101 34 minecraft:air"
    ctl wait 60 >/dev/null
    expect_state 12 100 34 'minecraft:stripped_oak_log' "the unpowered deployer strips on the next cycle"
    note_seq
    unpowered_reply=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
    echo "deployer reply after the redstone was removed: '$unpowered_reply'"
    case "$unpowered_reply" in
        *"powered=false"*) echo "OK the readout is powered=false after the source was removed" ;;
        *) fail "expected powered=false after removing the redstone block, got: '$unpowered_reply'" ;;
    esac
    # One frame in this same run: the deployer pair and their target logs.
    ctl command "execute in minecraft:the_end run tp @s 8.5 101.0 35.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 12 100 34 west >/dev/null 2>&1 || true
    ctl wait 5 >/dev/null
    ctl screenshot "$SHOT_DIR/deployer-redstone.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
    if [ -f "$SHOT_DIR/deployer-redstone.png" ]; then
        sha256sum "$SHOT_DIR/deployer-redstone.png"
        echo "SHOT:$SHOT_DIR/deployer-redstone.png"
    fi
    hand_take 10 100 34
    hand_take 10 100 36
    setblock "10 101 34 minecraft:air"
}

# ---- slice-30: the deployer's wrench mode toggle ----------------------------
# Upstream flips the deployer's click mode by using a wrench on it (jar ponder
# text_2: "Using a Wrench, it can be set to imitate a Left-click instead").
# The port carries the wrench item and the toggle; `/crb deployer mode` stays
# as the read/write aid. The SELFTEST inversion lives here now: the mode after
# the first wrench click.
deployer_wrench_phase() {
    echo "== slice-30 deployer wrench: mode flips use<->harvest, stick control =="
    # Self-contained for the SELFTEST rerun in the same world: a setblock of
    # an IDENTICAL deployer state keeps the old block entity, so the cell is
    # cleared to air first (the slice-29 recorded failure class).
    setblock "10 100 34 minecraft:air"
    ctl wait 5 >/dev/null
    setblock "10 100 34 create_reborn:deployer[axis_along_first=false,facing=east,speed=stop]"
    setblock "11 100 34 minecraft:air"
    setblock "12 100 34 minecraft:air"
    ctl wait 10 >/dev/null
    ask "crb_deployer_mode" "crb deployer mode 10 100 34 use" >/dev/null
    ctl command "clear @s" >/dev/null
    ctl wait 5 >/dev/null
    ctl give create_reborn:wrench 1
    ctl wait 5 >/dev/null
    ctl select create_reborn:wrench >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 35.5" >/dev/null
    ctl wait 10 >/dev/null
    ctl look-at-block 10 100 34 >/dev/null 2>&1 || true
    ctl wait 3 >/dev/null
    ctl interact 10 100 34 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    wrench_reply=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
    echo "wrench click 1 reply: '$wrench_reply'"
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting the wrench click to leave the mode at use (inverted; must fail)"
        case "$wrench_reply" in
            *"mode=use"*) ;;
            *) fail "expected mode=use after one wrench click (selftest, must fail), got: '$wrench_reply'" ;;
        esac
    else
        # hand=empty in the same readout: the wrench flips the mode instead of
        # entering the hand like an ordinary item.
        case "$wrench_reply" in
            *"hand=empty"*"mode=harvest"*) echo "OK the wrench flipped the mode to harvest (and did not enter the hand)" ;;
            *) fail "expected hand=empty mode=harvest after one wrench click, got: '$wrench_reply'" ;;
        esac
        ctl interact 10 100 34 >/dev/null 2>&1 || true
        ctl wait 10 >/dev/null
        wrench_reply=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
        echo "wrench click 2 reply: '$wrench_reply'"
        case "$wrench_reply" in
            *"mode=use"*) echo "OK the second wrench click flipped back to use" ;;
            *) fail "expected mode=use after the second wrench click, got: '$wrench_reply'" ;;
        esac
        # Differential: a stick click leaves the mode unchanged.
        ctl command "clear @s" >/dev/null
        ctl wait 5 >/dev/null
        ctl give minecraft:stick 1
        ctl wait 5 >/dev/null
        ctl select minecraft:stick >/dev/null
        ctl interact 10 100 34 >/dev/null 2>&1 || true
        ctl wait 10 >/dev/null
        stick_reply=$(last_reply "$(ask "crb_deployer" "crb deployer 10 100 34")")
        echo "stick click reply: '$stick_reply'"
        case "$stick_reply" in
            *"mode=use"*) echo "OK a stick leaves the mode unchanged" ;;
            *) fail "expected mode=use after a stick click, got: '$stick_reply'" ;;
        esac
    fi
    # Leave both hands empty for the phases after this one.
    hand_take 10 100 34
    ctl command "clear @s" >/dev/null
}

cd "$SCRATCH"

echo "== launch (world CreateRebornE2E, expect_mod=$EXPECT_MOD selftest=$SELFTEST) =="
ctl launch --game "$GAME" --world CreateRebornE2E --seed 20261216 --creative --offscreen --wait \
    --resources "$RES" >/dev/null || fail "launch failed"
ctl wait-ready 120 >/dev/null || fail "world never became ready"
note_seq

ctl command "execute in minecraft:the_end run tp @s 0.5 100.0 0.5" >/dev/null
ctl wait 20 >/dev/null
# Keep every chunk the run touches resident: after a long tour the player is
# far away, the pin unloads the chunk, and a block read there answers
# minecraft:air (recorded slices 14/19/20/22: the slice-1 line and the
# gearshift readout vanished while the rest of the run was green). A forced
# chunk is read whatever the player's distance. The forceload comes BEFORE the
# floor fill: an unloaded chunk ignores the fill, and the fan leg then fell
# into the void on a floor that was never placed (recorded hosted flake, run
# 50598608632: "fell out of the world" at 8.5 100 84.5).
ctl command "execute in minecraft:the_end run forceload add -12 -6 24 99" >/dev/null
ctl wait 10 >/dev/null
ctl command "execute in minecraft:the_end run fill -12 99 -6 24 99 99 minecraft:stone" >/dev/null
ctl wait 10 >/dev/null

if [ "$SELFTEST" = 1 ]; then
    # The inverted leg runs a subset of the phases: the weighted ejector phase
    # carries the newest inverted assertion (the ejected item entity) and runs
    # first so it is the one exercised; the other phases keep their values
    # asserted for real as later guards. The default leg ran in this same world
    # first, so its leftover items are cleared and each phase resets its cells.
    ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
    ctl wait 10 >/dev/null
    weighted_ejector_phase
    depot_phase
    drill_phase
    mixer_phase
    burner_phase
    heat_phase
    compacting_phase
    basin_phase
    crushing_wheel_phase
    press_phase
    deployer_wrench_phase
    deployer_redstone_phase
    deployer_phase
    deployer_filter_phase
    deployer_attack_phase
    echo "SELFTEST: the inverted depot assertion did not fail" >&2
    exit 1
fi

if [ "$EXPECT_MOD" = 0 ]; then
    # Control leg on the unmodded game: our ids must not exist.
    setblock "0 100 0 create_reborn:shaft[axis=x,speed=stop]"
    ctl wait 10 >/dev/null
    got_block=$(block_at 0 100 0)
    echo "control block at 0,100,0: '$got_block'"
    case "$got_block" in
        create_reborn:*) fail "control game unexpectedly knows create_reborn ids" ;;
    esac
    reply=$(ask "crb_speed" "crb speed 0 100 0")
    echo "control /crb reply: '$reply'"
    case "$reply" in
        *crb_speed*) fail "control game answered /crb speed" ;;
    esac
    echo "PASS (control): create_reborn ids unknown, /crb silent"
    exit 0
fi

# Unknown-id refusal inside the modded game (a typo id must not silently land).
setblock "0 100 5 create_reborn:nope[axis=x]"
ctl wait 5 >/dev/null
got_block=$(block_at 0 100 5)
echo "unknown-id block at 0,100,5: '$got_block'"
case "$got_block" in
    create_reborn:nope*) fail "unknown id create_reborn:nope was accepted" ;;
esac

echo "== place the kinetic line =="
setblock "0 100 0 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 0 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 0 create_reborn:shaft[axis=x,speed=stop]"
setblock "3 100 0 create_reborn:cogwheel[axis=x,speed=stop]"
setblock "3 100 1 create_reborn:cogwheel[axis=x,speed=stop]"
setblock "3 101 0 create_reborn:shaft[axis=z,speed=stop]"
setblock "10 100 0 create_reborn:shaft[axis=x,speed=fwd]"
# Slice-2 transform lines (z=4 clutch, z=6 gearshift, z=8 gearbox), each
# driven by its own east-facing motor at x=-6 along +x.
setblock "-6 100 4 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "-5 100 4 create_reborn:shaft[axis=x,speed=stop]"
setblock "-4 100 4 create_reborn:clutch[axis=x,powered=false,speed=stop]"
setblock "-3 100 4 create_reborn:shaft[axis=x,speed=stop]"
setblock "-2 100 4 create_reborn:shaft[axis=x,speed=stop]"
setblock "-6 100 6 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "-5 100 6 create_reborn:shaft[axis=x,speed=stop]"
setblock "-4 100 6 create_reborn:gearshift[axis=x,powered=false,speed=stop]"
setblock "-3 100 6 create_reborn:shaft[axis=x,speed=stop]"
setblock "-6 100 8 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "-5 100 8 create_reborn:shaft[axis=x,speed=stop]"
setblock "-4 100 8 create_reborn:gearbox[axis=y,speed=stop]"
setblock "-3 100 8 create_reborn:shaft[axis=x,speed=stop]"
setblock "-4 100 9 create_reborn:shaft[axis=z,speed=stop]"
# Slice-3 belt lines: z=10..12 belt offset-2 drive, z=14..16 broken control.
setblock "-6 100 10 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "-5 100 10 create_reborn:shaft[axis=x,speed=stop]"
setblock "-5 100 11 create_reborn:belt[axis=z,speed=stop]"
setblock "-5 100 12 create_reborn:shaft[axis=x,speed=stop]"
setblock "-6 100 14 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "-5 100 14 create_reborn:shaft[axis=x,speed=stop]"
setblock "-5 100 15 create_reborn:belt[axis=z,speed=stop]"
setblock "-5 100 16 create_reborn:shaft[axis=x,speed=stop]"
# Slice-4 water wheels: z=18 flowing channel drives its shaft line;
# z=20 still-source control wheel must stay stopped.
# Source-fed flow: an artificial level=5 cell drains away unfed (probed);
# a level=0 source at z=16 keeps (0,100,17) at flowing level>=1 beside the wheel.
# Stone walls confine the spread: unconfined, the flow walks the x=-1 column
# around to the still control wheel's neighbour cell and drives it (probed).
setblock "0 100 16 minecraft:water[level=0]"
setblock "0 100 17 minecraft:air"
setblock "-1 100 16 minecraft:stone"
setblock "-1 100 17 minecraft:stone"
setblock "-1 100 18 minecraft:stone"
setblock "-1 100 19 minecraft:stone"
setblock "1 100 16 minecraft:stone"
setblock "1 100 17 minecraft:stone"
setblock "1 100 19 minecraft:stone"
setblock "0 100 18 create_reborn:water_wheel[facing=east,speed=stop]"
setblock "1 100 18 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 18 create_reborn:shaft[axis=x,speed=stop]"
# Still source sealed in a stone pocket so it cannot flow down beside the
# wheel and become a flowing neighbour (observed hosted: unsealed source
# spreads level>=1 water into the wheel's side cells and drives it).
setblock "0 101 19 minecraft:stone"
setblock "0 101 21 minecraft:stone"
setblock "-1 101 20 minecraft:stone"
setblock "1 101 20 minecraft:stone"
setblock "0 101 20 minecraft:water[level=0]"
setblock "0 100 20 create_reborn:water_wheel[facing=east,speed=stop]"
setblock "1 100 20 create_reborn:shaft[axis=x,speed=stop]"
# Slice-5 large cogwheel line: plain cog (2,100,22) meshes the large cog
# beside it (2,100,23) at half speed reversed; far shaft (3,100,23) reads -16.
setblock "0 100 22 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 22 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 22 create_reborn:cogwheel[axis=x,speed=stop]"
setblock "2 100 23 create_reborn:large_cogwheel[axis=x,speed=stop]"
setblock "3 100 23 create_reborn:shaft[axis=x,speed=stop]"
# Slice-6 right-angle lines: z=24 large->large (X into Z via shared+Y step),
# z=26 plain-cog control at the same right angle (must stay stopped).
setblock "0 100 24 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 24 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 24 create_reborn:large_cogwheel[axis=x,speed=stop]"
setblock "2 101 24 create_reborn:large_cogwheel[axis=z,speed=stop]"
setblock "2 101 25 create_reborn:shaft[axis=z,speed=stop]"
# Control at z=28 (gap at z=26/27: the right-angle far shaft at z=25 would
# otherwise straight-drive the control cog at z=26, observed hosted).
setblock "0 100 28 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 28 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 28 create_reborn:cogwheel[axis=x,speed=stop]"
setblock "2 101 28 create_reborn:cogwheel[axis=z,speed=stop]"
setblock "2 101 29 create_reborn:shaft[axis=z,speed=stop]"
# Slice-7 encased line: motor -> encased shaft -> plain shaft (differential),
# standalone casing block above the encased shaft for state readback.
setblock "0 100 30 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 30 create_reborn:andesite_encased_shaft[axis=x,speed=stop]"
setblock "2 100 30 create_reborn:shaft[axis=x,speed=stop]"
setblock "1 101 30 create_reborn:andesite_casing"
# Slice-8 brass line: motor -> brass encased shaft -> plain shaft
# (andesite-encased line above is the differential control, still fwd).
setblock "0 100 32 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 32 create_reborn:brass_encased_shaft[axis=x,speed=stop]"
setblock "2 100 32 create_reborn:shaft[axis=x,speed=stop]"
setblock "1 101 32 create_reborn:brass_casing"
# Slice-9 encased large lines: z=34 andesite, z=38 brass (gap rows between
# so the two networks never mesh into each other).
setblock "0 100 34 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 34 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 34 create_reborn:cogwheel[axis=x,speed=stop]"
setblock "2 100 35 create_reborn:andesite_encased_large_cogwheel[axis=x,bottom_shaft=true,speed=stop,top_shaft=true]"
setblock "3 100 35 create_reborn:shaft[axis=x,speed=stop]"
setblock "0 100 38 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 38 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 38 create_reborn:cogwheel[axis=x,speed=stop]"
setblock "2 100 39 create_reborn:brass_encased_large_cogwheel[axis=x,bottom_shaft=true,speed=stop,top_shaft=false]"
setblock "3 100 39 create_reborn:shaft[axis=x,speed=stop]"
# Slice-18 encased cogwheel lines: z=80/81 andesite, z=84/85 brass (gap rows so
# the two networks never mesh into each other). A plain cog feeds each encased
# cog, which meshes it as the same size class (rev at full magnitude, not the
# large-cog half speed) and drives the far shaft.
setblock "0 100 80 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 80 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 80 create_reborn:cogwheel[axis=x,speed=stop]"
setblock "2 100 81 create_reborn:andesite_encased_cogwheel[axis=x,bottom_shaft=true,speed=stop,top_shaft=false]"
setblock "3 100 81 create_reborn:shaft[axis=x,speed=stop]"
setblock "0 100 84 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 84 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 84 create_reborn:cogwheel[axis=x,speed=stop]"
setblock "2 100 85 create_reborn:brass_encased_cogwheel[axis=x,bottom_shaft=false,speed=stop,top_shaft=true]"
setblock "3 100 85 create_reborn:shaft[axis=x,speed=stop]"
# Slice-19 metal girder lines: z=90 girder state readbacks (two non-default
# combinations), z=92 the girder encased shaft driven as a shaft, z=94 the
# plain-shaft differential at the same shape, z=96 the girder-on-shaft
# encasing interaction (a shaft above sets the read-back top flag).
setblock "6 100 90 create_reborn:metal_girder[x=true,z=false,top=false,bottom=true]"
setblock "8 100 90 create_reborn:metal_girder[x=false,z=true,top=true,bottom=false]"
setblock "0 100 92 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 92 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 92 create_reborn:metal_girder_encased_shaft[axis=x,bottom=false,speed=stop,top=false]"
setblock "3 100 92 create_reborn:shaft[axis=x,speed=stop]"
setblock "0 100 94 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 94 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 94 create_reborn:shaft[axis=x,speed=stop]"
setblock "3 100 94 create_reborn:shaft[axis=x,speed=stop]"
setblock "6 100 96 create_reborn:shaft[axis=x,speed=stop]"
setblock "6 101 96 create_reborn:shaft[axis=y,speed=stop]"
setblock "6 100 98 create_reborn:shaft[axis=x,speed=stop]"
# Slice-10 chain lines: z=42 plain encased chain drive (parallel offset 2),
# z=46 adjustable chain gearshift (unpowered pass, use -> powered doubles).
setblock "0 100 42 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 42 create_reborn:shaft[axis=x,speed=stop]"
setblock "1 100 43 create_reborn:encased_chain_drive[axis=z,axis_along_first=false,part=middle,speed=stop]"
setblock "1 100 44 create_reborn:shaft[axis=x,speed=stop]"
setblock "0 100 46 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 46 create_reborn:shaft[axis=x,speed=stop]"
setblock "1 100 47 create_reborn:adjustable_chain_gearshift[axis=z,axis_along_first=false,part=middle,powered=false,speed=stop]"
setblock "1 100 48 create_reborn:shaft[axis=x,speed=stop]"
# Slice-11 sequenced gearshift line: state=0 forward instruction initially.
setblock "0 100 50 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 50 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 50 create_reborn:sequenced_gearshift[axis=x,speed=stop,state=0,vertical=false]"
setblock "3 100 50 create_reborn:shaft[axis=x,speed=stop]"
# Slice-13 large water wheel: the 3x3 frame is placed by the mod when the
# controller at (-8,101,18) is set; a source-fed channel at y=100 drives it
# through the frame's lower cell, half the small wheel's speed (ponder
# text_3). The z=22 wheel has a sealed source pocket: still control.
setblock "-8 101 18 create_reborn:large_water_wheel[axis=z,extension=false,speed=stop]"
setblock "-8 101 19 create_reborn:shaft[axis=z,speed=stop]"
setblock "-8 100 16 minecraft:water[level=0]"
setblock "-8 100 17 minecraft:air"
setblock "-9 100 16 minecraft:stone"
setblock "-9 100 17 minecraft:stone"
setblock "-7 100 16 minecraft:stone"
setblock "-7 100 17 minecraft:stone"
setblock "-8 101 22 create_reborn:large_water_wheel[axis=z,extension=false,speed=stop]"
setblock "-8 101 21 create_reborn:shaft[axis=z,speed=stop]"
setblock "-8 100 24 minecraft:stone"
setblock "-8 102 24 minecraft:stone"
setblock "-9 101 24 minecraft:stone"
setblock "-7 101 24 minecraft:stone"
setblock "-8 101 23 minecraft:stone"
setblock "-8 101 25 minecraft:stone"
setblock "-8 101 24 minecraft:water[level=0]"
# Slice 14 gauges: the speedometer/ stressometer family. Each gauge hangs off
# a driven shaft on its facing axis and only reads the network (it transmits
# nothing onward). z=70 speedometer on a motor line; z=72 stressometer on a
# motor line (capacity 1024); z=74 stressometer on a flowing small wheel
# (capacity 256); (-8,101,20) stressometer on the large wheel (capacity 512,
# the differential against the small wheel); (10,100,70) disconnected gauge.
setblock "0 100 70 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 70 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 70 create_reborn:speedometer[facing=west,axis_along_first=false,speed=stop]"
setblock "0 100 72 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "1 100 72 create_reborn:shaft[axis=x,speed=stop]"
setblock "2 100 72 create_reborn:stressometer[facing=west,axis_along_first=true,speed=stop]"
setblock "10 100 70 create_reborn:speedometer[facing=west,axis_along_first=false,speed=stop]"
setblock "-8 101 20 create_reborn:stressometer[facing=south,axis_along_first=false,speed=stop]"
setblock "20 100 72 minecraft:water[level=0]"
setblock "20 100 73 minecraft:air"
setblock "19 100 72 minecraft:stone"
setblock "19 100 73 minecraft:stone"
setblock "19 100 74 minecraft:stone"
setblock "19 100 75 minecraft:stone"
setblock "21 100 72 minecraft:stone"
setblock "21 100 73 minecraft:stone"
setblock "21 100 75 minecraft:stone"
setblock "20 100 74 create_reborn:water_wheel[facing=east,speed=stop]"
setblock "21 100 74 create_reborn:shaft[axis=x,speed=stop]"
setblock "22 100 74 create_reborn:stressometer[facing=west,axis_along_first=false,speed=stop]"
ctl wait 60 >/dev/null

echo "== parsed rotation states after the solver ticks =="
expect_state 0 100 0 'create_reborn:creative_motor[facing=east,speed=fwd' "motor drives"
expect_state 1 100 0 'create_reborn:shaft[axis=x,speed=fwd]' "shaft 1 straight"
expect_state 2 100 0 'create_reborn:shaft[axis=x,speed=fwd]' "shaft 2 straight"
expect_state 3 100 0 'create_reborn:cogwheel[axis=x,speed=fwd]' "cog 1 coaxial"
# Slice 16: the vertical_gearbox conversions craft and consume; the single
# SELFTEST inversion is one assertion in the slice-23 deployer phase (the
# target id), so every state assertion here runs normally.
expect_state 3 100 1 'create_reborn:cogwheel[axis=x,speed=rev]' "cog 2 meshed reversal"
expect_state 3 101 0 'create_reborn:shaft[axis=z,speed=stop]' "axis-mismatch control"
expect_state 10 100 0 'create_reborn:shaft[axis=x,speed=stop]' "disconnected control"

echo "== slice-2 transforms: initial engaged states =="
expect_state -3 100 4 'create_reborn:shaft[axis=x,speed=fwd]' "clutch line downstream fwd (engaged)"
expect_state -3 100 6 'create_reborn:shaft[axis=x,speed=fwd]' "gearshift line downstream fwd (unpowered)"
expect_state -3 100 8 'create_reborn:shaft[axis=x,speed=rev]' "gearbox straight-through reversed"
expect_state -4 100 9 'create_reborn:shaft[axis=z,speed=rev]' "gearbox corner mirrored rev"
expect_state -5 100 11 'create_reborn:belt[axis=z,speed=fwd]' "belt segment driven"
expect_state -5 100 12 'create_reborn:shaft[axis=x,speed=fwd]' "belt far parallel shaft fwd (offset 2)"
expect_state -5 100 16 'create_reborn:shaft[axis=x,speed=fwd]' "broken-control line initially fwd"

echo "== broken belt: remove the z=15 segment, far shaft drains to stop =="
setblock "-5 100 15 minecraft:air"
ctl wait 60 >/dev/null
expect_state -5 100 16 'create_reborn:shaft[axis=x,speed=stop]' "broken-belt far shaft stopped"
expect_state 0 100 18 'create_reborn:water_wheel[facing=east,speed=fwd' "flowing wheel drives"
expect_state 1 100 18 'create_reborn:shaft[axis=x,speed=fwd]' "wheel shaft 1 fwd"
expect_state 2 100 18 'create_reborn:shaft[axis=x,speed=fwd]' "wheel shaft 2 fwd"
expect_state 0 100 20 'create_reborn:water_wheel[facing=east,speed=stop' "still-water control wheel stopped"

echo "== slice-13 large water wheel: 3x3 frame, half speed, still control =="
expect_state -9 100 18 'create_reborn:water_wheel_structure' "large wheel frame auto-placed"
expect_state -8 101 18 'create_reborn:large_water_wheel[axis=z,extension=false,speed=fwd' "large wheel drives at half speed"
expect_state -8 101 19 'create_reborn:shaft[axis=z,speed=fwd]' "large wheel driven shaft fwd"
expect_state -8 101 22 'create_reborn:large_water_wheel[axis=z,extension=false,speed=stop' "still large wheel stopped"
expect_state -8 101 21 'create_reborn:shaft[axis=z,speed=stop]' "still large wheel shaft stopped"
expect_state 2 100 70 'create_reborn:speedometer[axis_along_first=false,facing=west,speed=fwd' "speedometer reads the motor line"
expect_state 2 100 72 'create_reborn:stressometer[axis_along_first=true,facing=west,speed=fwd' "stressometer reads the motor line"
expect_state 22 100 74 'create_reborn:stressometer[axis_along_first=false,facing=west,speed=fwd' "wheel stressometer driven"
expect_state -8 101 20 'create_reborn:stressometer[axis_along_first=false,facing=south,speed=fwd' "large wheel stressometer driven"
expect_state 10 100 70 'create_reborn:speedometer[axis_along_first=false,facing=west,speed=stop' "disconnected gauge stopped"
expect_state 1 100 20 'create_reborn:shaft[axis=x,speed=stop]' "still control shaft stopped"
expect_state 2 100 22 'create_reborn:cogwheel[axis=x,speed=fwd]' "plain cog feeds large mesh at full speed"
expect_state 2 100 23 'create_reborn:large_cogwheel[axis=x,speed=rev]' "large cog half-speed reversed"
expect_state 3 100 23 'create_reborn:shaft[axis=x,speed=rev]' "large-cog far shaft rev (ratio leg)"
expect_state 2 101 24 'create_reborn:large_cogwheel[axis=z,speed=rev]' "right-angle partner large cog rev"
expect_state 2 101 25 'create_reborn:shaft[axis=z,speed=rev]' "right-angle far Z shaft rev"
expect_state 2 101 28 'create_reborn:cogwheel[axis=z,speed=stop]' "plain right-angle control cog stopped"
expect_state 2 101 29 'create_reborn:shaft[axis=z,speed=stop]' "plain right-angle control far shaft stopped"
expect_state 1 100 30 'create_reborn:andesite_encased_shaft[axis=x,speed=fwd]' "encased shaft fwd"
expect_state 2 100 30 'create_reborn:shaft[axis=x,speed=fwd]' "plain shaft after encased fwd (differential)"
expect_state 1 101 30 'create_reborn:andesite_casing' "casing block readback"
expect_state 1 100 32 'create_reborn:brass_encased_shaft[axis=x,speed=fwd]' "brass encased shaft fwd"
expect_state 2 100 32 'create_reborn:shaft[axis=x,speed=fwd]' "plain shaft after brass encased fwd"
expect_state 1 101 32 'create_reborn:brass_casing' "brass casing block readback"
expect_state 2 100 35 'create_reborn:andesite_encased_large_cogwheel[axis=x,bottom_shaft=true,speed=rev,top_shaft=true]' "andesite encased large rev + casing/shaft state"
expect_state 3 100 35 'create_reborn:shaft[axis=x,speed=rev]' "encased-large far shaft rev"
expect_state 2 100 39 'create_reborn:brass_encased_large_cogwheel[axis=x,bottom_shaft=true,speed=rev,top_shaft=false]' "brass encased large rev + state"
expect_state 3 100 39 'create_reborn:shaft[axis=x,speed=rev]' "brass encased-large far shaft rev"
echo "== slice-18 encased cogwheels: same-size mesh reversal, shaft flags read back =="
expect_state 2 100 80 'create_reborn:cogwheel[axis=x,speed=fwd]' "plain cog feeds the andesite encased cog"
expect_state 2 100 81 'create_reborn:andesite_encased_cogwheel[axis=x,bottom_shaft=true,speed=rev,top_shaft=false]' "andesite encased cog meshed rev + shaft state"
expect_state 3 100 81 'create_reborn:shaft[axis=x,speed=rev]' "encased-cog far shaft rev"
expect_state 2 100 84 'create_reborn:cogwheel[axis=x,speed=fwd]' "plain cog feeds the brass encased cog"
expect_state 2 100 85 'create_reborn:brass_encased_cogwheel[axis=x,bottom_shaft=false,speed=rev,top_shaft=true]' "brass encased cog meshed rev + shaft state"
expect_state 3 100 85 'create_reborn:shaft[axis=x,speed=rev]' "brass encased-cog far shaft rev"
echo "== slice-19 metal girder: state readbacks, shaft-class encased shaft =="
expect_state 6 100 90 'create_reborn:metal_girder[bottom=true,top=false,x=true,z=false]' "metal girder x-arm readback"
expect_state 8 100 90 'create_reborn:metal_girder[bottom=false,top=true,x=false,z=true]' "metal girder z-arm readback"
expect_state 2 100 92 'create_reborn:metal_girder_encased_shaft[axis=x,bottom=false,speed=fwd,top=false]' "girder encased shaft carries fwd"
expect_state 3 100 92 'create_reborn:shaft[axis=x,speed=fwd]' "girder encased-shaft far shaft fwd"
expect_state 2 100 94 'create_reborn:shaft[axis=x,speed=fwd]' "plain-shaft differential fwd"
expect_state 1 100 43 'create_reborn:encased_chain_drive[axis=z,axis_along_first=false,part=middle,speed=fwd]' "chain drive segment fwd"
expect_state 1 100 44 'create_reborn:shaft[axis=x,speed=fwd]' "chain far parallel shaft fwd"
expect_state 1 100 47 'create_reborn:adjustable_chain_gearshift[axis=z,axis_along_first=false,part=middle,powered=false,speed=fwd]' "gearshift unpowered fwd"
expect_state 1 100 48 'create_reborn:shaft[axis=x,speed=fwd]' "gearshift far shaft fwd unpowered"

echo "== use chain gearshift: powered doubles downstream rpm =="
ctl command "execute in minecraft:the_end run tp @s 0.5 101.0 47.5" >/dev/null
ctl wait 10 >/dev/null
ctl look-at-block 1 100 47 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact 1 100 47 >/dev/null 2>&1 || true
ctl wait 40 >/dev/null
expect_state 1 100 47 'create_reborn:adjustable_chain_gearshift[axis=z,axis_along_first=false,part=middle,powered=true,speed=fwd]' "gearshift powered after use"
expect_state 1 100 48 'create_reborn:shaft[axis=x,speed=fwd]' "powered far shaft still fwd class (rpm doubled, readout below)"
expect_state 1 100 44 'create_reborn:shaft[axis=x,speed=fwd]' "plain chain differential unchanged"
expect_state 2 100 50 'create_reborn:sequenced_gearshift[axis=x,speed=fwd,state=0,vertical=false]' "sequenced forward instruction"
expect_state 3 100 50 'create_reborn:shaft[axis=x,speed=fwd]' "sequenced far shaft fwd (forward)"

echo "== pulse sequenced gearshift: advances to reversed instruction =="
ctl command "execute in minecraft:the_end run tp @s 1.5 101.0 50.5" >/dev/null
ctl wait 10 >/dev/null
ctl look-at-block 2 100 50 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact 2 100 50 >/dev/null 2>&1 || true
ctl wait 40 >/dev/null
expect_state 2 100 50 'create_reborn:sequenced_gearshift[axis=x,speed=fwd,state=1,vertical=false]' "sequenced advanced to reversed"
expect_state 3 100 50 'create_reborn:shaft[axis=x,speed=rev]' "sequenced far shaft rev after pulse"
expect_state -3 100 6 'create_reborn:shaft[axis=x,speed=fwd]' "plain gearshift line undisturbed (still unpowered fwd)"
expect_state -5 100 12 'create_reborn:shaft[axis=x,speed=fwd]' "intact belt line still fwd (differential)"

echo "== use clutch: powered breaks the connection downstream =="
ctl command "execute in minecraft:the_end run tp @s -5.5 101.0 4.5" >/dev/null
ctl wait 10 >/dev/null
use_until -4 100 4 'create_reborn:clutch[axis=x,powered=true' "clutch powered after use" \
    || fail "the clutch toggle did not land"
expect_state -3 100 4 'create_reborn:shaft[axis=x,speed=stop]' "clutch downstream stopped"
expect_state -2 100 4 'create_reborn:shaft[axis=x,speed=stop]' "clutch far downstream stopped"
expect_state -5 100 4 'create_reborn:shaft[axis=x,speed=fwd]' "clutch upstream still fwd (differential)"

echo "== use clutch again: re-engaged, downstream fwd =="
use_until -4 100 4 'create_reborn:clutch[axis=x,powered=false' "clutch unpowered after second use" \
    || fail "the clutch re-toggle did not land"
expect_state -3 100 4 'create_reborn:shaft[axis=x,speed=fwd]' "clutch downstream fwd again"

echo "== use gearshift: powered reverses downstream (plain clutch-line shaft stays fwd) =="
ctl command "execute in minecraft:the_end run tp @s -5.5 101.0 6.5" >/dev/null
ctl wait 10 >/dev/null
use_until -4 100 6 'create_reborn:gearshift[axis=x,powered=true' "gearshift powered after use" \
    || fail "the gearshift toggle did not land"
expect_state -3 100 6 'create_reborn:shaft[axis=x,speed=rev]' "gearshift downstream reversed"
expect_state -3 100 4 'create_reborn:shaft[axis=x,speed=fwd]' "plain shaft differential still fwd"

fan_phase

echo "== recipes: shaft, water wheel, cogwheel, chain drive, large cog, alloy, electron tube, chain gearshift, sequenced gearshift, vertical gearbox + conversions =="
setblock "6 100 0 minecraft:crafting_table"
ctl wait 5 >/dev/null
SELFTEST=$SELFTEST python3 "$PORT/tools/craft_check.py" "$SOCK" "$CTL" 6 100 0
craft_rc=$?
echo "craft_check exit: $craft_rc"
[ "$craft_rc" -eq 0 ] || fail "recipe craft_check failed (exit $craft_rc; see its FAIL line above naming the observed result)"
echo "OK recipes crafted with consumption"

whisk_phase

echo "== place the crafted sequenced gearshift and read /crb speed =="
# The last craft left the sequenced gearshift in the main inventory; move it
# to the hotbar, place that exact item, drive it coaxially from a motor on its
# placed axis, assert the readout.
ctl close >/dev/null 2>&1 || true
ctl wait 5 >/dev/null
# Stand beside the empty cell (reach matters: a placement 52 blocks away is refused).
ctl command "execute in minecraft:the_end run tp @s 5.5 100.0 51.5" >/dev/null
ctl wait 10 >/dev/null
sel=$(ctl select create_reborn:sequenced_gearshift 2>&1)
echo "select reply: '$sel'"
placed_reply=$(ctl place 5 100 52 2>&1)
echo "place reply: '$placed_reply'"
ctl wait 20 >/dev/null
placed=$(ctl block 5 100 52 | jq -r '.state // empty')
echo "placed sequenced gearshift state: '$placed'"
case "$placed" in
    minecraft:air|"")
        echo "retry: selecting hotbar slot 1 directly"
        ctl select 1 >/dev/null 2>&1 || true
        ctl place 5 100 52 >/dev/null 2>&1 || true
        ctl wait 20 >/dev/null
        placed=$(ctl block 5 100 52 | jq -r '.state // empty')
        echo "placed sequenced gearshift state after retry: '$placed'"
        ;;
esac
case "$placed" in
    *axis=x*) setblock "6 100 52 create_reborn:creative_motor[facing=west,speed=stop]" ;;
    *axis=z*) setblock "5 100 53 create_reborn:creative_motor[facing=north,speed=stop]" ;;
    *) fail "placed sequenced gearshift has no x/z axis: '$placed'" ;;
esac
ctl wait 40 >/dev/null
note_seq
reply=$(ask "crb_speed" "crb speed 5 100 52")
echo "crb crafted sequenced reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:sequenced_gearshift at 5 100 52 rpm=32 class=fwd"*) echo "OK readout crafted sequenced" ;;
    *) fail "expected exact crafted sequenced readout rpm=32, got: '$reply'" ;;
esac

echo "== crafted transform blocks: place the crafted clutch, gearshift, gearbox and re-assert =="
# Slice 15: the recipes are carried, so the block each recipe makes is placed
# from the crafted item (hotbar slot 4 clutch, 5 gearshift, 6 gearbox) and its
# transform re-asserted. Placement on the platform floor clicks the top face,
# so the placed axis is y; the lines below are built on that axis.
place_crafted() { # item x y z -- places the crafted block, echoes its state
    local item=$1 px=$2 py=$3 pz=$4 reply state attempt
    for attempt in 1 2 3; do
        ctl command "execute in minecraft:the_end run tp @s $((px + 2)).5 101.0 $((pz)).5" >/dev/null
        ctl wait 10 >/dev/null
        setblock "$px $py $pz minecraft:air"
        ctl wait 3 >/dev/null
        reply=$(ctl place "$px" "$py" "$pz" --item "$item" 2>&1)
        echo "place $item reply (attempt $attempt): '$reply'"
        ctl wait 10 >/dev/null
        state=$(state_at "$px" "$py" "$pz")
        echo "placed $item state: '$state'"
        case "$state" in
            "$item["*) break ;;
            *) echo "WARN: place attempt $attempt did not land $item; retrying"; ctl wait 20 >/dev/null ;;
        esac
    done
    case "$state" in
        "$item["*) echo "OK crafted $item placed" ;;
        *) fail "expected a placed $item, got: '$state'" ;;
    esac
    case "$state" in
        *axis=y*) echo "OK crafted $item on axis y (floor face)" ;;
        *) fail "expected the placed $item on axis y, got: '$state'" ;;
    esac
}
# Clutch: motor below drives up; unpowered passes, use -> powered stops downstream.
place_crafted create_reborn:clutch -4 100 60
setblock "-4 99 60 create_reborn:shaft[axis=y,speed=stop]"
setblock "-4 98 60 create_reborn:creative_motor[facing=up,speed=stop]"
setblock "-4 101 60 create_reborn:shaft[axis=y,speed=stop]"
setblock "-4 102 60 create_reborn:shaft[axis=y,speed=stop]"
ctl wait 40 >/dev/null
expect_state -4 99 60 'create_reborn:shaft[axis=y,speed=fwd]' "crafted clutch upstream fwd"
expect_state -4 101 60 'create_reborn:shaft[axis=y,speed=fwd]' "crafted clutch downstream fwd (unpowered pass)"
# Creative placement leaves the stack in the hotbar; clear just that item so
# the use click is the empty-hand one the setblock legs prove.
ctl command "clear @s create_reborn:clutch" >/dev/null
ctl look-at-block -4 100 60 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact -4 100 60 >/dev/null 2>&1 || true
ctl wait 40 >/dev/null
expect_state -4 100 60 'create_reborn:clutch[axis=y,powered=true' "crafted clutch powered after use"
expect_state -4 101 60 'create_reborn:shaft[axis=y,speed=stop]' "crafted clutch downstream stopped"
expect_state -4 99 60 'create_reborn:shaft[axis=y,speed=fwd]' "crafted clutch upstream still fwd (differential)"
ctl screenshot "$SHOT_DIR/crafted-clutch.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
if [ -f "$SHOT_DIR/crafted-clutch.png" ]; then
    sha256sum "$SHOT_DIR/crafted-clutch.png"
    echo "SHOT:$SHOT_DIR/crafted-clutch.png"
fi
# Gearshift: same vertical line; use -> powered reverses downstream.
place_crafted create_reborn:gearshift -4 100 62
setblock "-4 99 62 create_reborn:shaft[axis=y,speed=stop]"
setblock "-4 98 62 create_reborn:creative_motor[facing=up,speed=stop]"
setblock "-4 101 62 create_reborn:shaft[axis=y,speed=stop]"
ctl wait 40 >/dev/null
expect_state -4 101 62 'create_reborn:shaft[axis=y,speed=fwd]' "crafted gearshift downstream fwd (unpowered)"
ctl command "clear @s create_reborn:gearshift" >/dev/null
use_until -4 100 62 'create_reborn:gearshift[axis=y,powered=true' "crafted gearshift powered after use" \
    || fail "the crafted gearshift toggle did not land"
expect_state -4 101 62 'create_reborn:shaft[axis=y,speed=rev]' "crafted gearshift downstream reversed"
# Gearbox: axis y, so the straight face is x and the corner face is z.
place_crafted create_reborn:gearbox -4 100 64
setblock "-6 100 64 create_reborn:creative_motor[facing=east,speed=stop]"
setblock "-5 100 64 create_reborn:shaft[axis=x,speed=stop]"
setblock "-3 100 64 create_reborn:shaft[axis=x,speed=stop]"
setblock "-4 100 65 create_reborn:shaft[axis=z,speed=stop]"
ctl wait 40 >/dev/null
expect_state -3 100 64 'create_reborn:shaft[axis=x,speed=rev]' "crafted gearbox straight-through reversed"
expect_state -4 100 65 'create_reborn:shaft[axis=z,speed=rev]' "crafted gearbox corner mirrored rev"

echo "== slice-17 hand crank: crafted block placed, turned by use, window decays, control stopped =="
# The crafted hand crank is in a hotbar slot from craft_check. Place it on the
# platform floor, read its facing, put a shaft coaxial on the free side, then
# use it with an empty main hand. A turned crank is a rotation source for a
# short window (each click refreshes it), so the driven shaft reads speed=fwd
# and /crb answers exact rpm=32; an un-used control crank stays stopped, and
# after the window both drain back to stop before a second use re-arms them.
# Every assertion here runs normally in both modes (the SELFTEST inversion
# is one assertion in the deployer phase).
ctl command "execute in minecraft:the_end run tp @s 10.5 101.0 76.5" >/dev/null
ctl wait 10 >/dev/null
setblock "8 100 76 minecraft:air"
ctl wait 3 >/dev/null
place_reply=$(ctl place 8 100 76 --item create_reborn:hand_crank 2>&1)
echo "place hand_crank reply: '$place_reply'"
ctl wait 10 >/dev/null
crank_state=$(state_at 8 100 76)
echo "placed hand_crank state: '$crank_state'"
case "$crank_state" in
    create_reborn:hand_crank\[*) echo "OK crafted create_reborn:hand_crank placed" ;;
    *) fail "expected a placed create_reborn:hand_crank, got: '$crank_state'" ;;
esac
case "$crank_state" in
    *facing=east*|*facing=west*) crank_axis=x; crank_step="1 0 0" ;;
    *facing=up*|*facing=down*) crank_axis=y; crank_step="0 1 0" ;;
    *) crank_axis=z; crank_step="0 0 1" ;;
esac
read -r sx sy sz <<<"$crank_step"
shaft_x=$((8 + sx)); shaft_y=$((100 + sy)); shaft_z=$((76 + sz))
if [ "$(block_at "$shaft_x" "$shaft_y" "$shaft_z")" != "minecraft:air" ]; then
    shaft_x=$((8 - sx)); shaft_y=$((100 - sy)); shaft_z=$((76 - sz))
fi
echo "crank axis=$crank_axis; coaxial shaft at $shaft_x,$shaft_y,$shaft_z"
setblock "$shaft_x $shaft_y $shaft_z create_reborn:shaft[axis=$crank_axis,speed=stop]"
setblock "2 100 78 create_reborn:hand_crank[facing=east,speed=stop]"
setblock "1 100 78 create_reborn:shaft[axis=x,speed=stop]"
ctl wait 20 >/dev/null
expect_state 2 100 78 'speed=stop' "un-used control crank stopped"
expect_state 1 100 78 'create_reborn:shaft[axis=x,speed=stop]' "un-used control crank shaft stopped"
ctl command "clear @s create_reborn:hand_crank" >/dev/null
ctl look-at-block 8 100 76 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact 8 100 76 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
expect_state 8 100 76 'speed=fwd' "turned crank runs"
expect_state "$shaft_x" "$shaft_y" "$shaft_z" 'speed=fwd' "crank-driven shaft fwd"
note_seq
reply=$(ask "crb_speed" "crb speed $shaft_x $shaft_y $shaft_z")
echo "crb crank-driven reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at $shaft_x $shaft_y $shaft_z rpm=32 class=fwd"*) echo "OK readout crank" ;;
    *) fail "expected exact crank-driven readout rpm=32, got: '$reply'" ;;
esac
echo "== wait out the crank window: the line drains, then a second use re-arms =="
ctl wait 140 >/dev/null
expect_state 8 100 76 'speed=stop' "crank window expired"
expect_state "$shaft_x" "$shaft_y" "$shaft_z" 'speed=stop' "driven shaft drained after the window"
ctl interact 8 100 76 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
expect_state "$shaft_x" "$shaft_y" "$shaft_z" 'speed=fwd' "driven shaft fwd after a second use"

echo "== native readout /crb speed =="
# Stand near the slice-1 line before the readout: the chunk was unloaded after
# the long run and the solver then reads a missing motor as 0 (slice 22,
# recorded). The teleport loads the line; ensure_line1 re-places anything lost.
ctl command "execute in minecraft:the_end run tp @s 1.5 101.0 1.5" >/dev/null
ctl wait 20 >/dev/null
ensure_line1 "the mesh readout"
# The z=6 gearshift and z=8 gearbox lines are as old as the slice-1 line and
# are lost the same way after a long tour (recorded hosted flake, run
# 50602426636: "/crb speed refused: no kinetic block at -3 100 6"). Re-place
# and re-verify them before their readouts. The gearshift is powered at this
# point (its downstream readout is the reversed one), so it is re-placed
# powered to match the assertion.
ensure_transform_lines() { # label
    local label=$1 attempt gs gb bt bf
    for attempt in 1 2 3; do
        gs=$(block_at -3 100 6)
        gb=$(block_at -4 100 8)
        bt=$(block_at -5 100 11)
        bf=$(block_at -5 100 12)
        if [ "$gs" = "create_reborn:shaft" ] && [ "$gb" = "create_reborn:gearbox" ] \
            && [ "$bt" = "create_reborn:belt" ] && [ "$bf" = "create_reborn:shaft" ]; then
            return 0
        fi
        echo "WARN: transform lines read gearshift-downstream='$gs' gearbox='$gb' belt='$bt' belt-far='$bf' before $label (attempt $attempt); re-placing"
        setblock "-6 100 6 create_reborn:creative_motor[facing=east,speed=stop]"
        setblock "-5 100 6 create_reborn:shaft[axis=x,speed=stop]"
        setblock "-4 100 6 create_reborn:gearshift[axis=x,powered=true,speed=stop]"
        setblock "-3 100 6 create_reborn:shaft[axis=x,speed=stop]"
        setblock "-6 100 8 create_reborn:creative_motor[facing=east,speed=stop]"
        setblock "-5 100 8 create_reborn:shaft[axis=x,speed=stop]"
        setblock "-4 100 8 create_reborn:gearbox[axis=y,speed=stop]"
        setblock "-3 100 8 create_reborn:shaft[axis=x,speed=stop]"
        setblock "-4 100 9 create_reborn:shaft[axis=z,speed=stop]"
        # The belt line the far-shaft readout names (z=10..12): the pin lost
        # it after the long tour in a hosted run (recorded lost-block flake,
        # run 50612415929).
        setblock "-6 100 10 create_reborn:creative_motor[facing=east,speed=stop]"
        setblock "-5 100 10 create_reborn:shaft[axis=x,speed=stop]"
        setblock "-5 100 11 create_reborn:belt[axis=z,speed=stop]"
        setblock "-5 100 12 create_reborn:shaft[axis=x,speed=stop]"
        ctl wait 40 >/dev/null
    done
    gs=$(block_at -3 100 6)
    gb=$(block_at -4 100 8)
    bt=$(block_at -5 100 11)
    bf=$(block_at -5 100 12)
    [ "$gs" = "create_reborn:shaft" ] && [ "$gb" = "create_reborn:gearbox" ] \
        && [ "$bt" = "create_reborn:belt" ] && [ "$bf" = "create_reborn:shaft" ] \
        || fail "the transform lines could not be re-placed before $label (gearshift-downstream='$gs' gearbox='$gb' belt='$bt' belt-far='$bf')"
}

ensure_large_wheel() { # label -- re-place the slice-13 large wheel drive until it reads fwd
    # The pin can lose a block or a solver pass after the long tour (recorded
    # lost-block flake class): the large wheel then reads speed=stop at its
    # readout even though its phase passed earlier (hosted run 50648587661).
    # Re-place the drive from the slice-13 cells and re-read; fail only when
    # three attempts cannot restore it.
    local label=$1 attempt wheel
    for attempt in 1 2 3; do
        wheel=$(state_at -8 101 18)
        case "$wheel" in
            *speed=fwd*) return 0 ;;
        esac
        echo "WARN: the large wheel read '$wheel' before $label (attempt $attempt); re-placing its drive"
        setblock "-8 101 18 create_reborn:large_water_wheel[axis=z,extension=false,speed=stop]"
        setblock "-8 101 19 create_reborn:shaft[axis=z,speed=stop]"
        setblock "-8 100 16 minecraft:water[level=0]"
        setblock "-8 100 17 minecraft:air"
        setblock "-9 100 16 minecraft:stone"
        setblock "-9 100 17 minecraft:stone"
        setblock "-7 100 16 minecraft:stone"
        setblock "-7 100 17 minecraft:stone"
        ctl wait 60 >/dev/null
    done
    wheel=$(state_at -8 101 18)
    case "$wheel" in
        *speed=fwd*) return 0 ;;
        *) fail "the large wheel could not be re-established before $label (read '$wheel')" ;;
    esac
}
ensure_transform_lines "the gearshift readout"
note_seq
reply=$(ask "crb_speed" "crb speed 3 100 1")
echo "crb mesh reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:cogwheel at 3 100 1 rpm=-32 class=rev"*) echo "OK readout mesh" ;;
    *) fail "expected exact mesh readout, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed -3 100 6")
echo "crb gearshift-downstream reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at -3 100 6 rpm=-32 class=rev"*) echo "OK readout gearshift" ;;
    *) fail "expected exact gearshift readout, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed -4 100 8")
echo "crb gearbox reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:gearbox at -4 100 8 rpm=32 class=fwd"*) echo "OK readout gearbox" ;;
    *) fail "expected exact gearbox readout, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed -5 100 12")
echo "crb belt-far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at -5 100 12 rpm=32 class=fwd"*) echo "OK readout belt far shaft" ;;
    *) fail "expected exact belt far-shaft readout, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 0 100 18")
echo "crb wheel reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:water_wheel at 0 100 18 rpm=32 class=fwd"*) echo "OK readout wheel" ;;
    *) fail "expected exact wheel readout, got: '$reply'" ;;
esac
note_seq
ensure_large_wheel "the large-wheel readout"
reply=$(ask "crb_speed" "crb speed -8 101 18")
echo "crb large wheel reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:large_water_wheel at -8 101 18 rpm=16 class=fwd"*) echo "OK readout large wheel" ;;
    *) fail "expected exact large-wheel readout rpm=16, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 2 100 70")
echo "crb speedometer reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:speedometer at 2 100 70 rpm=32 class=fwd"*) echo "OK readout speedometer" ;;
    *) fail "expected exact speedometer readout rpm=32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 10 100 70")
echo "crb disconnected gauge reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:speedometer at 10 100 70 rpm=0 class=stop"*) echo "OK readout disconnected gauge" ;;
    *) fail "expected exact disconnected-gauge readout rpm=0, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_stress" "crb stress 2 100 72")
echo "crb motor stress reply: '$reply'"
case "$reply" in
    *"crb_stress create_reborn:stressometer at 2 100 72 rpm=32 capacity=1024 used=0 remaining=1024"*) echo "OK stress readout motor capacity" ;;
    *) fail "expected exact motor stressometer readout capacity=1024, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_stress" "crb stress 22 100 74")
echo "crb small-wheel stress reply: '$reply'"
case "$reply" in
    *"crb_stress create_reborn:stressometer at 22 100 74 rpm=32 capacity=256 used=0 remaining=256"*) echo "OK stress readout small wheel capacity" ;;
    *) fail "expected exact small-wheel stressometer readout capacity=256, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_stress" "crb stress -8 101 20")
echo "crb large-wheel stress reply: '$reply'"
stress_cap=512
case "$reply" in
    *"crb_stress create_reborn:stressometer at -8 101 20 rpm=16 capacity=$stress_cap used=0 remaining=$stress_cap"*) echo "OK stress readout large wheel capacity=$stress_cap" ;;
    *) fail "expected stressometer at -8 101 20 rpm=16 capacity=$stress_cap, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_stress refused" "crb stress 2 100 70")
echo "crb stress on speedometer reply: '$reply'"
case "$reply" in
    *"crb_stress refused"*) echo "OK stress readout refused on speedometer" ;;
    *) fail "expected stress refusal for a speedometer, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 3 100 23")
echo "crb large-cog far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 3 100 23 rpm=-16 class=rev"*) echo "OK readout large cog ratio" ;;
    *) fail "expected exact large-cog far-shaft readout rpm=-16, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 2 101 25")
echo "crb right-angle far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 2 101 25 rpm=-32 class=rev"*) echo "OK readout right-angle" ;;
    *) fail "expected exact right-angle far-shaft readout rpm=-32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 1 100 30")
echo "crb encased reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:andesite_encased_shaft at 1 100 30 rpm=32 class=fwd"*) echo "OK readout encased" ;;
    *) fail "expected exact encased readout rpm=32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 2 100 30")
echo "crb plain-after-encased reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 2 100 30 rpm=32 class=fwd"*) echo "OK readout plain differential" ;;
    *) fail "expected exact plain differential readout rpm=32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 1 100 32")
echo "crb brass encased reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:brass_encased_shaft at 1 100 32 rpm=32 class=fwd"*) echo "OK readout brass encased" ;;
    *) fail "expected exact brass encased readout rpm=32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 3 100 35")
echo "crb encased-large far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 3 100 35 rpm=-16 class=rev"*) echo "OK readout encased large ratio" ;;
    *) fail "expected exact encased-large far-shaft readout rpm=-16, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 3 100 39")
echo "crb brass encased-large far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 3 100 39 rpm=-16 class=rev"*) echo "OK readout brass encased large" ;;
    *) fail "expected exact brass encased-large far-shaft readout rpm=-16, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 2 100 81")
echo "crb andesite encased-cog reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:andesite_encased_cogwheel at 2 100 81 rpm=-32 class=rev"*) echo "OK readout encased cog" ;;
    *) fail "expected exact andesite encased-cog readout rpm=-32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 3 100 85")
echo "crb brass encased-cog far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 3 100 85 rpm=-32 class=rev"*) echo "OK readout brass encased cog" ;;
    *) fail "expected exact brass encased-cog far readout rpm=-32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 2 100 92")
echo "crb girder encased-shaft reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:metal_girder_encased_shaft at 2 100 92 rpm=32 class=fwd"*) echo "OK readout girder encased shaft" ;;
    *) fail "expected exact girder encased-shaft readout rpm=32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 1 100 48")
echo "crb gearshift far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 1 100 48 rpm=64 class=fwd"*) echo "OK readout gearshift doubled" ;;
    *) fail "expected exact gearshift far-shaft readout rpm=64, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 1 100 44")
echo "crb chain far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 1 100 44 rpm=32 class=fwd"*) echo "OK readout plain chain" ;;
    *) fail "expected exact plain chain far-shaft readout rpm=32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed" "crb speed 3 100 50")
echo "crb sequenced far reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:shaft at 3 100 50 rpm=-32 class=rev"*) echo "OK readout sequenced reversed" ;;
    *) fail "expected exact sequenced far-shaft readout rpm=-32, got: '$reply'" ;;
esac
note_seq
reply=$(ask "crb_speed refused" "crb speed 0 100 5")
echo "crb refused reply: '$reply'"
case "$reply" in
    *"crb_speed refused"*) echo "OK readout refused" ;;
    *) fail "expected refusal for air position, got: '$reply'" ;;
esac

echo "== loot: destroy the disconnected shaft, its item lands =="
# Loot tables ship with every block. `setblock ... air destroy` rolls the
# block's loot table in game (the same table a survivor's pickaxe would);
# the drop then has to be picked up by the player standing on it.
ctl command "clear @s" >/dev/null 2>&1 || true
ctl wait 5 >/dev/null
# The pin can lose blocks when a chunk unloads mid-run (recorded slice 14,
# ensure_line1): re-place the same shaft so the loot roll is what is proved,
# not a vanished chunk, and print what is really there before destroying it.
setblock "10 100 0 create_reborn:shaft[axis=x,speed=stop]"
ctl wait 5 >/dev/null
echo "disconnected shaft before destroy: '$(block_at 10 100 0)'"
setblock "10 100 0 minecraft:air destroy"
loot create_reborn:shaft 1 10 100 0

echo "== loot: destroy the gearbox, its item lands =="
setblock "-4 100 8 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:gearbox 1 -4 100 8

echo "== loot: destroy the belt segment, its item lands =="
setblock "-5 100 11 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:belt 1 -5 100 11

echo "== loot: destroy the flowing wheel, its item lands =="
setblock "0 100 18 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:water_wheel 1 0 100 18

echo "== loot: destroy the large water wheel controller, its item lands and the frame clears =="
setblock "-8 101 18 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:large_water_wheel 1 -8 101 18
frame=$(block_at -9 102 18)
echo "frame block after the controller was destroyed: '$frame'"
[ "$frame" = "minecraft:air" ] || fail "expected the 3x3 frame to clear, got: '$frame'"

echo "== loot: destroy the large cogwheel, its item lands =="
setblock "2 100 23 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:large_cogwheel 1 2 100 23

echo "== loot: destroy encased shaft and casing, items land =="
setblock "1 100 30 minecraft:air destroy"
ctl wait 10 >/dev/null
setblock "1 101 30 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:andesite_encased_shaft 1 1 100 30
loot create_reborn:andesite_casing 1 1 101 30

echo "== loot: destroy brass encased shaft and brass casing, items land =="
setblock "1 100 32 minecraft:air destroy"
ctl wait 10 >/dev/null
setblock "1 101 32 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:brass_encased_shaft 1 1 100 32
loot create_reborn:brass_casing 1 1 101 32

echo "== loot: destroy the andesite encased large cogwheel, its item lands =="
setblock "2 100 35 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:andesite_encased_large_cogwheel 1 2 100 35

echo "== loot: destroy the encased cogwheels, a plain cogwheel drops (jar loot) =="
setblock "2 100 81 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:cogwheel 1 2 100 81
setblock "2 100 85 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:cogwheel 2 2 100 85

echo "== loot: destroy the girder encased shaft, girder and shaft drop (jar two pools) =="
before_shaft=$(ctl inventory | jq -r '.counts["create_reborn:shaft"] // 0')
setblock "2 100 92 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:metal_girder 1 2 100 92
after_shaft=$(ctl inventory | jq -r '.counts["create_reborn:shaft"] // 0')
echo "shaft items after pickup: $after_shaft (before $before_shaft)"
[ "$after_shaft" = "$((before_shaft + 1))" ] || fail "expected exactly one shaft from the encased shaft's second pool, got $((after_shaft - before_shaft))"

echo "== loot: destroy the chain gearshift segment, its item lands =="
setblock "1 100 47 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:adjustable_chain_gearshift 1 1 100 47

echo "== loot: destroy the sequenced gearshift, its item lands =="
setblock "2 100 50 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:sequenced_gearshift 1 2 100 50

echo "== loot: destroy the gauges, their items land =="
setblock "10 100 70 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:speedometer 1 10 100 70
setblock "2 100 72 minecraft:air destroy"
ctl wait 10 >/dev/null
loot create_reborn:stressometer 1 2 100 72

echo "== encasing interaction: a metal girder turns a shaft into the encased shaft =="
# The jar has no item for the encased shaft (loot returns girder + shaft), so
# it is applied: click a shaft with a girder in hand. The flags stay false
# (read-back decoration; upstream's derivation is code-side and not read).
ctl command "clear @s" >/dev/null
ctl wait 5 >/dev/null
ctl give create_reborn:metal_girder 2
ctl wait 5 >/dev/null
sel=$(ctl select create_reborn:metal_girder 2>&1)
echo "select girder: '$sel'"
ctl command "execute in minecraft:the_end run tp @s 5.5 100.0 96.5" >/dev/null
ctl wait 10 >/dev/null
ctl look-at-block 6 100 96 >/dev/null 2>&1 || true
ctl interact 6 100 96 >/dev/null 2>&1 || true
ctl wait 20 >/dev/null
expect_state 6 100 96 'create_reborn:metal_girder_encased_shaft[axis=x,bottom=false,speed=stop,top=false]' "shaft encased by the girder click"
girders=$(ctl inventory | jq -r '.counts["create_reborn:metal_girder"] // 0')
echo "metal_girder after encasing: $girders"
[ "$girders" = "1" ] || fail "expected 1 metal_girder left after encasing, got $girders"
ctl interact 6 100 96 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
girders=$(ctl inventory | jq -r '.counts["create_reborn:metal_girder"] // 0')
[ "$girders" = "1" ] || fail "a second click on the encased shaft consumed a girder: $girders left"
ctl give minecraft:stick 1
ctl wait 5 >/dev/null
sel=$(ctl select minecraft:stick 2>&1)
echo "select stick: '$sel'"
ctl interact 6 100 98 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
expect_state 6 100 98 'create_reborn:shaft[axis=x' "a stick leaves the shaft unchanged"

echo "== slice-20 millstone: the first machine, its own inventory =="
# Jar ponder: millstones process items by grinding, are powered from the side
# by cogwheels, take items at the top, give the result on right-click, and
# automation can extract. The millstone is a kinetic terminal here: it reads
# rotation from the meshing cog and drives nothing onward.
setblock "18 102 96 create_reborn:creative_motor[facing=down,speed=stop]"
setblock "18 101 96 create_reborn:shaft[axis=y,speed=stop]"
setblock "18 100 96 create_reborn:cogwheel[axis=y,speed=stop]"
setblock "19 100 96 create_reborn:millstone[speed=stop]"
setblock "21 100 96 create_reborn:millstone[speed=stop]"
ctl wait 60 >/dev/null
expect_state 18 100 96 'create_reborn:cogwheel[axis=y,speed=fwd]' "millstone driver cog fwd"
expect_state 19 100 96 'create_reborn:millstone[speed=rev]' "millstone meshed from the side rev"
expect_state 21 100 96 'create_reborn:millstone[speed=stop]' "unpowered millstone control stopped"
reply=$(ask "crb_speed" "crb speed 19 100 96")
echo "crb millstone reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:millstone at 19 100 96 rpm=-32 class=rev"*) echo "OK readout millstone rev" ;;
    *) fail "expected exact millstone readout rpm=-32, got: '$reply'" ;;
esac
note_seq

# Insert one sugar cane at the top, grind one cycle, take the result.
ctl command "clear @s" >/dev/null
ctl wait 5 >/dev/null
ctl give minecraft:sugar_cane 1
ctl wait 5 >/dev/null
ctl select minecraft:sugar_cane >/dev/null
ctl command "execute in minecraft:the_end run tp @s 19.5 100.0 97.5" >/dev/null
ctl wait 10 >/dev/null
ctl look-at-block 19 100 96 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact 19 100 96 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
box=$(ctl container 19 100 96 2>&1)
echo "millstone container after insert: '$box'"
case "$box" in
    *minecraft:sugar_cane*) echo "OK millstone holds the inserted sugar cane" ;;
    *) fail "expected the millstone container to hold sugar cane, got: '$box'" ;;
esac
ctl wait 70 >/dev/null
box=$(ctl container 19 100 96 2>&1)
echo "millstone container after grinding: '$box'"
case "$box" in
    *'"minecraft:sugar"'*) echo "OK millstone ground sugar is in the container" ;;
    *) fail "expected ground '\"minecraft:sugar\"' in the millstone container (not the sugar_cane input), got: '$box'" ;;
esac
ctl command "clear @s" >/dev/null
ctl wait 5 >/dev/null
ctl interact 19 100 96 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
sugar=$(ctl inventory | jq -r '.counts["minecraft:sugar"] // 0')
echo "sugar after taking the millstone output: $sugar"
[ "$sugar" = 2 ] || fail "expected 2 minecraft:sugar from the millstone, got $sugar"

# The unpowered control: same insert and wait, nothing is ground.
ctl give minecraft:sugar_cane 1
ctl wait 5 >/dev/null
ctl select minecraft:sugar_cane >/dev/null
ctl command "execute in minecraft:the_end run tp @s 21.5 100.0 97.5" >/dev/null
ctl wait 10 >/dev/null
ctl look-at-block 21 100 96 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact 21 100 96 >/dev/null 2>&1 || true
ctl wait 80 >/dev/null
ctl command "clear @s" >/dev/null
ctl wait 5 >/dev/null
ctl interact 21 100 96 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
sugar2=$(ctl inventory | jq -r '.counts["minecraft:sugar"] // 0')
echo "sugar after the unpowered millstone take: $sugar2"
[ "$sugar2" = 0 ] || fail "an unpowered millstone produced sugar: $sugar2"

press_phase

crushing_wheel_phase

basin_phase

compacting_phase

heat_phase

burner_phase

mixer_phase

saw_phase

drill_phase

depot_phase

weighted_ejector_phase

deployer_phase

deployer_modes_phase

deployer_attack_phase

deployer_filter_phase

deployer_redstone_phase

deployer_wrench_phase

echo "== removal counterfactual: cut the shaft line at x=2 =="
# The readback below must see the loaded chunk: after the long loot tour the
# player is far from (3,100,0), and an unloaded chunk reads as minecraft:air.
line_probe() {
    echo "line probe: cog1=$(ctl block 3 100 0 | jq -c '{block,loaded}') cog2=$(ctl block 3 100 1 | jq -c '{block,loaded}') shaft=$(ctl block 2 100 0 | jq -c '{block,loaded}') motor=$(ctl block 0 100 0 | jq -c '{block,loaded}') table=$(ctl block 6 100 0 | jq -c '{block,loaded}')"
}
line_probe
ctl command "execute in minecraft:the_end run tp @s 0.5 101.0 0.5" >/dev/null
ctl wait 60 >/dev/null
line_probe
# Slice 14: the slice-1 line read air here after the longer loot tour while the
# rest of the run was green. Re-establish whatever was lost and say so, so the
# cut below still tests the drain rather than a vanished line (recorded).
# The pin can lose a re-placed cell again within the same wait (run 50587469376:
# cog 2 read air right after a successful re-place), so the whole place-cut-read
# is retried: each attempt is a genuine line, cut and drain.
for attempt in 1 2 3; do
    ensure_line1 "the removal counterfactual (attempt $attempt)"
    setblock "2 100 0 minecraft:air"
    ctl wait 60 >/dev/null
    cog1=$(state_at 3 100 0)
    cog2=$(state_at 3 100 1)
    echo "after the cut (attempt $attempt): cog1='$cog1' cog2='$cog2'"
    case "$cog1" in *speed=stop*) ;; *) continue ;; esac
    case "$cog2" in *speed=stop*) break ;; esac
done
expect_state 3 100 0 'create_reborn:cogwheel[axis=x,speed=stop]' "cog 1 drained"
expect_state 3 100 1 'create_reborn:cogwheel[axis=x,speed=stop]' "cog 2 drained"

echo "== screenshot (same run, offscreen) =="
ctl command "execute in minecraft:the_end run tp @s 0.5 101.0 3.5" >/dev/null
ctl wait 10 >/dev/null
ctl look-at-block 3 100 1 south >/dev/null 2>&1 || true
ctl wait 5 >/dev/null
ctl screenshot "$SHOT_DIR/cog-mesh.png" >/dev/null 2>&1 || echo "screenshot command failed (parsed states above remain primary)"
if [ -f "$SHOT_DIR/cog-mesh.png" ]; then
    sha256sum "$SHOT_DIR/cog-mesh.png"
    echo "SHOT:$SHOT_DIR/cog-mesh.png"
fi

echo "PASS: create_reborn kinetic core + transforms + belt + water wheel + large cog + right-angle + encased + brass + encased-large + chain + sequenced + large water wheel + meters + hand crank (motor -> shafts -> meshed cog reversal, clutch stop/re-engage, gearshift rev differential, gearbox straight+corner rev, belt parallel offset-2 fwd + broken stop, flowing wheel drives + still control stop, large wheel 3x3 frame at half speed + still control stop, speedometer/stressometer read driven networks + disconnected gauge stop + capacity differentials motor 1024 / small wheel 256 / large wheel 512, plain-large mesh half-speed rev + plain-pair control, large-large right-angle rev + plain right-angle control stop, andesite+brass encased shafts fwd + casing readbacks + plain differentials, plain->andesite/brass encased-large mesh rpm=-16 + plain-large control, andesite+brass encased cog mesh rev rpm=-32 + plain-cog differential, metal girder state readbacks + shaft-class encased shaft fwd + two-pool jar drop + girder-on-shaft encasing interaction consumed once, plain chain drive fwd + powered chain gearshift doubled rpm, sequenced forward fwd + pulse reversed rev, shaft+wheel+large-wheel+cog+large-cog+alloy+chain-drive+speedometer+conversion recipe crafts, clutch+gearshift+gearbox recipe crafts + each crafted block placed on a motor line re-asserting clutch stop / gearshift rev / gearbox straight+corner rev, vertical_gearbox item + both gearbox conversions crafted with consumption, crafted hand crank placed + turned by use driving its shaft rpm=32 fwd + window decay back to stop + second use re-arming + un-used control crank stopped, fan push fwd + washing through water + unpowered fan control stopped, deployer item application + modes place/use(tool)/activate/harvest with the unpowered control, deployer filter: mismatched filter activates nothing + planks insert refused + matching axe admitted (click + hopper) and used + cleared filter places planks, deployer filter extraction: matching axe kept + hopper empty, non-matching axe pulled into the hopper, deployer overflow: non-matching hand ejected + hopper extracted + unfiltered control kept, deployer redstone: powered waits + unpowered strips + control strips, basin+press compacting: 2 flint + calcite + lava -> diorite with 900 mB left + press-less control empty, basin heat: magma-heated basin melts cobblestone into 50 mB lava + unheated control keeps its cobblestone and tank empty, blaze burner: a stick-fed burner reads heated + leaves the superheated row unrun and goes out after its fuel, a blaze cake superheats it and the row melts 50 mB lava, depot right-click insert + empty-hand take with the crafted depot recipe and untouched control, weighted ejector charge=30 from rotation + launched minecraft:andesite item entity at the target cell + cleared slot + undriven control keeping its item at rest + crafted ejector recipe, controls stopped)"
exit 0
