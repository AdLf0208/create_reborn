#!/usr/bin/env bash
# In-game check for the Create Reborn kinetic core (slice 1).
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
#   SELFTEST=1 tools/e2e.sh  # inverts the mesh assertion: MUST exit 1 naming
#                            # the observed rev state.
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

PORT=/home/adlf/Desktop/all_the_mods_10_rust_rewrite/ports/create_reborn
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

cd "$SCRATCH"

echo "== launch (world CreateRebornE2E, expect_mod=$EXPECT_MOD selftest=$SELFTEST) =="
ctl launch --game "$GAME" --world CreateRebornE2E --seed 20261216 --creative --offscreen --wait \
    --resources "$RES" >/dev/null || fail "launch failed"
ctl wait-ready 120 >/dev/null || fail "world never became ready"
note_seq

ctl command "execute in minecraft:the_end run tp @s 0.5 100.0 0.5" >/dev/null
ctl wait 20 >/dev/null
ctl command "execute in minecraft:the_end run fill -12 99 -6 14 99 6 minecraft:stone" >/dev/null
ctl wait 10 >/dev/null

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
ctl wait 60 >/dev/null

echo "== parsed rotation states after the solver ticks =="
expect_state 0 100 0 'create_reborn:creative_motor[facing=east,speed=fwd' "motor drives"
expect_state 1 100 0 'create_reborn:shaft[axis=x,speed=fwd]' "shaft 1 straight"
expect_state 2 100 0 'create_reborn:shaft[axis=x,speed=fwd]' "shaft 2 straight"
expect_state 3 100 0 'create_reborn:cogwheel[axis=x,speed=fwd]' "cog 1 coaxial"
if [ "$SELFTEST" = 1 ]; then
    expect_state 3 100 1 'create_reborn:cogwheel[axis=x,speed=fwd]' "SELFTEST inverted mesh (must fail)"
else
    expect_state 3 100 1 'create_reborn:cogwheel[axis=x,speed=rev]' "cog 2 meshed reversal"
fi
expect_state 3 101 0 'create_reborn:shaft[axis=z,speed=stop]' "axis-mismatch control"
expect_state 10 100 0 'create_reborn:shaft[axis=x,speed=stop]' "disconnected control"

echo "== native readout /crb speed =="
note_seq
reply=$(ask "crb_speed" "crb speed 3 100 1")
echo "crb mesh reply: '$reply'"
case "$reply" in
    *"crb_speed create_reborn:cogwheel at 3 100 1 rpm=-32 class=rev"*) echo "OK readout mesh" ;;
    *) fail "expected exact mesh readout, got: '$reply'" ;;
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
setblock "10 100 0 minecraft:air destroy"
ctl command "execute in minecraft:the_end run tp @s 10.5 100.0 0.5" >/dev/null
ctl wait 30 >/dev/null
inv=$(ctl inventory | jq -r '.counts["create_reborn:shaft"] // 0')
echo "shaft items after destroying the disconnected shaft: $inv"
[ "$inv" = "1" ] || fail "expected exactly 1 shaft from its loot table, inventory has $inv"

echo "== removal counterfactual: cut the shaft line at x=2 =="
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

echo "PASS: create_reborn kinetic core (motor -> shafts -> meshed cog reversal, controls stopped)"
exit 0
