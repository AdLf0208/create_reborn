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
# item entities along its facing and washes items through a water catalyst;
# the SELFTEST inversion lives there now: the washed item).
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
#   SELFTEST=1 tools/e2e.sh  # runs the fan phase only, inverting one
#                            # assertion (the washed item): MUST exit 1
#                            # naming what it saw.
#   EXPECT_MOD=0 tools/e2e.sh  # control leg on the unmodded game: the mod's
#                            # ids must be unknown and /crb must not answer.
#
# Screenshots are taken inside this same run (--offscreen), after the parsed
# assertions pass; the caller read-opens them and records verdict + sha256,
# then deletes the PNGs (they never ship).
set -uo pipefail

if [ "${REGFILTER_SELFTEST:-0}" = 1 ]; then
    SELFTEST=1
fi
SELFTEST=${SELFTEST:-0}
EXPECT_MOD=${EXPECT_MOD:-1}

CLONE=${CLONE:-$PWD}
PORT=${PORT:-$CLONE}
GAME=${GAME:-$HOME/.cache/crb-e2e-root/exports/create_reborn/horizon-client}
CTL=${CTL:-/home/adlf/Desktop/all_the_mods_10_rust_rewrite/ports/_shared/bin/horizon-7ec3f5b/horizon-ctl}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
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

setblock() { # args...
    ctl command "execute in minecraft:the_end run setblock $*" >/dev/null
}

ensure_line1() { # label -- the slice-1 line can be dropped by the pin after a
    # long run (chunk not resident at read time; recorded in slice 14), and a
    # re-place can itself race the chunk load ("Could not set the block",
    # recorded slice 19). Retry the re-place until both cells read back, and
    # say so rather than reading a vanished line as a port verdict.
    local label=$1 attempt cog1 cog2
    for attempt in 1 2 3; do
        cog1=$(block_at 3 100 0)
        cog2=$(block_at 3 100 1)
        if [ "$cog1" = "create_reborn:cogwheel" ] && [ "$cog2" = "create_reborn:cogwheel" ]; then
            return 0
        fi
        echo "WARN: the slice-1 line read cog1='$cog1' cog2='$cog2' before $label (attempt $attempt); re-placing the line"
        setblock "0 100 0 create_reborn:creative_motor[facing=east,speed=stop]"
        setblock "1 100 0 create_reborn:shaft[axis=x,speed=stop]"
        setblock "2 100 0 create_reborn:shaft[axis=x,speed=stop]"
        setblock "3 100 0 create_reborn:cogwheel[axis=x,speed=stop]"
        setblock "3 100 1 create_reborn:cogwheel[axis=x,speed=stop]"
        ctl wait 60 >/dev/null
    done
    cog1=$(block_at 3 100 0)
    cog2=$(block_at 3 100 1)
    [ "$cog1" = "create_reborn:cogwheel" ] && [ "$cog2" = "create_reborn:cogwheel" ] \
        || fail "the slice-1 line could not be re-placed before $label (cog1='$cog1' cog2='$cog2')"
}

loot() { # item want bx by bz -- teleport to the block centre, retrying the pickup
    local item=$1 want=$2 bx=$3 by=$4 bz=$5 got=0 i cx cz
    cx=$(awk -v b="$bx" 'BEGIN{printf "%.1f", b+0.5}')
    cz=$(awk -v b="$bz" 'BEGIN{printf "%.1f", b+0.5}')
    for i in 1 2 3; do
        ctl command "execute in minecraft:the_end run tp @s $cx $by.0 $cz" >/dev/null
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
    push_before=$(item_field 14 100 84 x)
    echo "pushed item before: '$push_before'"
    ctl wait 30 >/dev/null
    push_after=$(item_field 14 100 84 x)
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
    ctl wait 60 >/dev/null
    still_stack_after=$(item_stack 14 100 88)
    still_x_after=$(item_field 14 100 88 x)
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
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: expecting minecraft:not_obsidian from the washing fan (inverted; must fail)"
        [ "$washed_id" = "minecraft:not_obsidian" ] || fail "expected minecraft:not_obsidian (selftest, must fail), got: $washed_id"
    else
        [ "$wash_after" = "minecraft:obsidian x1" ] || fail "expected the washed item minecraft:obsidian x1, got: '$wash_after'"
        case "$fan_done" in
            *"progress=0 "*) echo "OK fan progress restarted after the cycle" ;;
            *) fail "expected progress=0 after the completed cycle, got: '$fan_done'" ;;
        esac
    fi
}

cd "$SCRATCH"

echo "== launch (world CreateRebornE2E, expect_mod=$EXPECT_MOD selftest=$SELFTEST) =="
ctl launch --game "$GAME" --world CreateRebornE2E --seed 20261216 --creative --offscreen --wait \
    --resources "$RES" >/dev/null || fail "launch failed"
ctl wait-ready 120 >/dev/null || fail "world never became ready"
note_seq

ctl command "execute in minecraft:the_end run tp @s 0.5 100.0 0.5" >/dev/null
ctl wait 20 >/dev/null
ctl command "execute in minecraft:the_end run fill -12 99 -6 24 99 99 minecraft:stone" >/dev/null
ctl wait 10 >/dev/null

if [ "$SELFTEST" = 1 ]; then
    # The inverted leg runs the fan phase only: it carries the one inverted
    # assertion, and a full rerun kept dying on unrelated earlier flakes
    # before reaching it (recorded slice-21 history). The default leg ran in
    # this same world first, so its leftover dropped items are cleared before
    # the stack reads.
    ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
    ctl wait 10 >/dev/null
    fan_phase
    echo "SELFTEST: the inverted fan assertion did not fail" >&2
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
# SELFTEST inversion is one assertion in the slice-20 millstone phase below,
# so every state assertion here runs normally.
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
ctl look-at-block -4 100 4 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact -4 100 4 >/dev/null 2>&1 || true
ctl wait 40 >/dev/null
expect_state -4 100 4 'create_reborn:clutch[axis=x,powered=true' "clutch powered after use"
expect_state -3 100 4 'create_reborn:shaft[axis=x,speed=stop]' "clutch downstream stopped"
expect_state -2 100 4 'create_reborn:shaft[axis=x,speed=stop]' "clutch far downstream stopped"
expect_state -5 100 4 'create_reborn:shaft[axis=x,speed=fwd]' "clutch upstream still fwd (differential)"

echo "== use clutch again: re-engaged, downstream fwd =="
ctl interact -4 100 4 >/dev/null 2>&1 || true
ctl wait 40 >/dev/null
expect_state -4 100 4 'create_reborn:clutch[axis=x,powered=false' "clutch unpowered after second use"
expect_state -3 100 4 'create_reborn:shaft[axis=x,speed=fwd]' "clutch downstream fwd again"

echo "== use gearshift: powered reverses downstream (plain clutch-line shaft stays fwd) =="
ctl command "execute in minecraft:the_end run tp @s -5.5 101.0 6.5" >/dev/null
ctl wait 10 >/dev/null
ctl look-at-block -4 100 6 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact -4 100 6 >/dev/null 2>&1 || true
ctl wait 40 >/dev/null
expect_state -4 100 6 'create_reborn:gearshift[axis=x,powered=true' "gearshift powered after use"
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
ctl look-at-block -4 100 62 >/dev/null 2>&1 || true
ctl wait 3 >/dev/null
ctl interact -4 100 62 >/dev/null 2>&1 || true
ctl wait 40 >/dev/null
expect_state -4 100 62 'create_reborn:gearshift[axis=y,powered=true' "crafted gearshift powered after use"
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
# SELFTEST inverts exactly one assertion: the driven shaft after the first use.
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
ensure_line1 "the mesh readout"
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
ensure_line1 "the removal counterfactual"
setblock "2 100 0 minecraft:air"
ctl wait 60 >/dev/null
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

echo "PASS: create_reborn kinetic core + transforms + belt + water wheel + large cog + right-angle + encased + brass + encased-large + chain + sequenced + large water wheel + meters + hand crank (motor -> shafts -> meshed cog reversal, clutch stop/re-engage, gearshift rev differential, gearbox straight+corner rev, belt parallel offset-2 fwd + broken stop, flowing wheel drives + still control stop, large wheel 3x3 frame at half speed + still control stop, speedometer/stressometer read driven networks + disconnected gauge stop + capacity differentials motor 1024 / small wheel 256 / large wheel 512, plain-large mesh half-speed rev + plain-pair control, large-large right-angle rev + plain right-angle control stop, andesite+brass encased shafts fwd + casing readbacks + plain differentials, plain->andesite/brass encased-large mesh rpm=-16 + plain-large control, andesite+brass encased cog mesh rev rpm=-32 + plain-cog differential, metal girder state readbacks + shaft-class encased shaft fwd + two-pool jar drop + girder-on-shaft encasing interaction consumed once, plain chain drive fwd + powered chain gearshift doubled rpm, sequenced forward fwd + pulse reversed rev, shaft+wheel+large-wheel+cog+large-cog+alloy+chain-drive+speedometer+conversion recipe crafts, clutch+gearshift+gearbox recipe crafts + each crafted block placed on a motor line re-asserting clutch stop / gearshift rev / gearbox straight+corner rev, vertical_gearbox item + both gearbox conversions crafted with consumption, crafted hand crank placed + turned by use driving its shaft rpm=32 fwd + window decay back to stop + second use re-arming + un-used control crank stopped, fan push fwd + washing through water + unpowered fan control stopped, controls stopped)"
exit 0
