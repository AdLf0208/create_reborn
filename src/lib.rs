//! Create Reborn — the one `impl Hooks` at the crate root.
//!
//! Kinetic core: a creative motor seeds rotation, shafts carry it straight
//! along their `axis`, and a cogwheel meshing beside another cogwheel
//! reverses it. Slice 2 adds the inline transforms — a powered clutch breaks
//! the straight connection, a powered gearshift reverses it, right-clicking
//! either toggles `powered` — and the gearbox, which relays rotation to
//! every face reversed. Slice 3 adds the belt: segments feed from a shaft
//! at their side and drive the parallel shaft at their end, identical speed
//! and direction. Slice 4 adds the water wheel: a second rotation source
//! that seeds the network only beside flowing water. The rules live in
//! [`runtime`] (pure, unit-tested);
//! this module is only the glue:
//!
//! | Hook | When it runs | What the glue does |
//! |---|---|---|
//! | [`Hooks::block_changed`] | a block state was committed | seeds a re-solve from the changed position when one of our blocks changes |
//! | [`Hooks::level_tick_post`] | after a level's tick pass, that level in place | re-solves each tracked motor's network from live block states and writes the speed class into each block's `speed` property |
//! | [`Hooks::server_tick`] | start of a running server tick | drops all state when the world epoch changes |
//! | [`Hooks::player_command`] | a player typed `/crb speed …` | re-solves the queried block's network and replies with the exact state and RPM |
//! | [`Hooks::right_click_block`] | a player right-clicked a block | turns a hand crank (refreshing its window), toggles `powered`/`state` on a clutch/gearshift/sequenced gearshift, flips a deployer's click mode when a wrench is held, and seeds a re-solve |
//! | [`Hooks::inventory_move_item`] | a hopper is about to move one item between containers | refuses the extraction of an item matching a deployer's filter (the filter's extraction half) |
//!
//! Reads happen through the level in place (never a bare position), and writes
//! go through `set_block_property`, which leaves the block entity alone. The
//! solved speed is recomputed from the world every tick pass — slice 1 keeps
//! no saved compound of its own (recorded deviation in `notes.md`).
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard};

use mod_api::{
    self, BlockChangedEvent, BlockUpdateFlags, Command, Flow, Hand, Hooks, Host, HostSide,
    InventoryMoveItemEvent, LevelHost, LevelKey, LevelRef, LevelTickPostEvent, PlayerCommandEvent,
    RegisterCommandsEvent, Registrar, RegistrationContext, RightClickBlockEvent, ServerHost,
    ServerTickEvent, ServerTickPhase, Tag, Text, WorldEpoch,
};

mod machine;
pub mod runtime;

use runtime::{Axis, Kind, Node};

const SHAFT: &str = "create_reborn:shaft";
const COGWHEEL: &str = "create_reborn:cogwheel";
const MOTOR: &str = "create_reborn:creative_motor";
const CLUTCH: &str = "create_reborn:clutch";
const GEARSHIFT: &str = "create_reborn:gearshift";
const GEARBOX: &str = "create_reborn:gearbox";
const BELT: &str = "create_reborn:belt";
const WATER_WHEEL: &str = "create_reborn:water_wheel";
const LARGE_COGWHEEL: &str = "create_reborn:large_cogwheel";
const ENCASED_SHAFT: &str = "create_reborn:andesite_encased_shaft";
const BRASS_ENCASED_SHAFT: &str = "create_reborn:brass_encased_shaft";
const ENCASED_LARGE_COGWHEEL: &str = "create_reborn:andesite_encased_large_cogwheel";
const BRASS_ENCASED_LARGE_COGWHEEL: &str = "create_reborn:brass_encased_large_cogwheel";
const ENCASED_COGWHEEL: &str = "create_reborn:andesite_encased_cogwheel";
const BRASS_ENCASED_COGWHEEL: &str = "create_reborn:brass_encased_cogwheel";
const METAL_GIRDER: &str = "create_reborn:metal_girder";
const METAL_GIRDER_ENCASED_SHAFT: &str = "create_reborn:metal_girder_encased_shaft";
const CHAIN_DRIVE: &str = "create_reborn:encased_chain_drive";
const CHAIN_GEARSHIFT: &str = "create_reborn:adjustable_chain_gearshift";
const SEQUENCED_GEARSHIFT: &str = "create_reborn:sequenced_gearshift";
const LARGE_WATER_WHEEL: &str = "create_reborn:large_water_wheel";
const WATER_WHEEL_STRUCTURE: &str = "create_reborn:water_wheel_structure";
const SPEEDOMETER: &str = "create_reborn:speedometer";
const STRESSOMETER: &str = "create_reborn:stressometer";
const HAND_CRANK: &str = "create_reborn:hand_crank";
const MILLSTONE: &str = "create_reborn:millstone";
const PRESS: &str = "create_reborn:mechanical_press";
const CRUSHING_WHEEL: &str = "create_reborn:crushing_wheel";
const BASIN: &str = "create_reborn:basin";
const MIXER: &str = "create_reborn:mechanical_mixer";
const BLAZE_BURNER: &str = "create_reborn:blaze_burner";
const ENCASED_FAN: &str = "create_reborn:encased_fan";
const MECHANICAL_SAW: &str = "create_reborn:mechanical_saw";
const MECHANICAL_DRILL: &str = "create_reborn:mechanical_drill";
const DEPLOYER: &str = "create_reborn:deployer";
const DEPOT: &str = "create_reborn:depot";
const WEIGHTED_EJECTOR: &str = "create_reborn:weighted_ejector";
/// The wrench item: its click flips a deployer's mode instead of entering the hand.
const WRENCH: &str = "create_reborn:wrench";
const WATER: &str = "minecraft:water";
/// Every block id this mod solves over.
const OURS: [&str; 34] = [
    SHAFT,
    COGWHEEL,
    MOTOR,
    CLUTCH,
    GEARSHIFT,
    GEARBOX,
    BELT,
    WATER_WHEEL,
    LARGE_COGWHEEL,
    ENCASED_SHAFT,
    BRASS_ENCASED_SHAFT,
    ENCASED_LARGE_COGWHEEL,
    BRASS_ENCASED_LARGE_COGWHEEL,
    ENCASED_COGWHEEL,
    BRASS_ENCASED_COGWHEEL,
    CHAIN_DRIVE,
    CHAIN_GEARSHIFT,
    SEQUENCED_GEARSHIFT,
    LARGE_WATER_WHEEL,
    WATER_WHEEL_STRUCTURE,
    SPEEDOMETER,
    STRESSOMETER,
    HAND_CRANK,
    METAL_GIRDER_ENCASED_SHAFT,
    MILLSTONE,
    PRESS,
    CRUSHING_WHEEL,
    ENCASED_FAN,
    MECHANICAL_SAW,
    MECHANICAL_DRILL,
    DEPLOYER,
    BASIN,
    MIXER,
    WEIGHTED_EJECTOR,
];
/// Largest network one solve walks. Slice-1 networks are a handful of blocks;
/// the cap keeps a stray motor in a huge build from stalling a tick pass.
const MAX_NODES: usize = 512;
/// How long a hand crank keeps turning after the last right-click, in ticks.
/// Port constant: upstream turns while the button is held; a hold repeats the
/// click, so each click refreshes this window and the crank stops shortly
/// after release.
const CRANK_TICKS: u32 = 100;

#[derive(Default)]
struct Core {
    epoch: Option<WorldEpoch>,
    /// Kinetic positions that changed and owe a re-solve at the next pass.
    /// Seeding from the changed block (not only from motors) is what drains a
    /// network that lost its motor — or never had one — back to `stop`.
    dirty: HashSet<(LevelKey, [i32; 3])>,
    /// Large-wheel controllers placed since the last pass: their 3x3 frame
    /// is filled at the next pass (multi-block extension placement).
    pending_fill: HashSet<(LevelKey, [i32; 3])>,
    /// Large-wheel controllers removed since the last pass: their frame
    /// blocks are cleared at the next pass.
    pending_clear: HashSet<(LevelKey, [i32; 3])>,
    /// Turned hand cranks and the ticks left in their window; the expiry
    /// seeds one settle pass so the network drains back to `stop`.
    cranking: HashMap<(LevelKey, [i32; 3]), u32>,
}

#[derive(Default)]
struct Mod {
    core: Mutex<Core>,
}

impl Mod {
    fn core(&self) -> MutexGuard<'_, Core> {
        self.core.lock().expect("create_reborn state lock poisoned")
    }

    /// Marks every water-wheel or large-wheel controller within two blocks
    /// of `pos` for a re-solve. A 3x3 frame puts its controller up to two
    /// blocks from a water or frame change, so a plain 6-neighbour check
    /// would miss the wheel when the water touches an extension cell.
    fn seed_wheels_near(&self, level: &dyn LevelHost, dimension: LevelKey, pos: [i32; 3]) {
        let mut found = Vec::new();
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -2..=2 {
                    let at = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
                    let Some(state) = level.block_state(at) else {
                        continue;
                    };
                    let Some(name) = level.state_block(state) else {
                        continue;
                    };
                    if name == WATER_WHEEL || name == LARGE_WATER_WHEEL {
                        found.push(at);
                    }
                }
            }
        }
        if found.is_empty() {
            return;
        }
        let mut core = self.core();
        for at in found {
            core.dirty.insert((dimension, at));
        }
    }
}

/// One kinetic block read from a state string: its id, node, and speed class.
struct Live {
    name: String,
    node: Node,
    speed: String,
    /// The `head` property (mixer only; empty elsewhere).
    head: String,
    /// The `powered` property (clutch/gearshift only; false elsewhere).
    powered: bool,
    /// The sequenced gearshift `state` mode index (0 elsewhere).
    seq_state: u8,
}

/// The block id of a state string (`create_reborn:shaft[axis=x]` ->
/// `create_reborn:shaft`).
fn block_name(state: &str) -> &str {
    state.split_once('[').map_or(state, |(name, _)| name)
}

fn parse_state(text: &str) -> Option<Live> {
    let (name, props) = text.split_once('[').unwrap_or((text, ""));
    let props = props.strip_suffix(']').unwrap_or(props);
    let get = |key: &str| -> String {
        props
            .split(',')
            .find_map(|pair| {
                let (k, v) = pair.split_once('=')?;
                (k == key).then(|| v.to_owned())
            })
            .unwrap_or_default()
    };
    let speed = get("speed");
    let head = get("head");
    let powered = get("powered") == "true";
    let seq_state: u8 = get("state").parse().unwrap_or(0);
    let axis_of = |get: &dyn Fn(&str) -> String| match get("axis").as_str() {
        "x" => Axis::X,
        "y" => Axis::Y,
        _ => Axis::Z,
    };
    let node = match name {
        SHAFT
        | COGWHEEL
        | LARGE_COGWHEEL
        | ENCASED_SHAFT
        | BRASS_ENCASED_SHAFT
        | ENCASED_LARGE_COGWHEEL
        | BRASS_ENCASED_LARGE_COGWHEEL
        | ENCASED_COGWHEEL
        | BRASS_ENCASED_COGWHEEL
        | METAL_GIRDER_ENCASED_SHAFT => Node {
            pos: [0, 0, 0],
            kind: match name {
                SHAFT => Kind::Shaft,
                LARGE_COGWHEEL => Kind::LargeCogwheel,
                ENCASED_SHAFT => Kind::EncasedShaft,
                BRASS_ENCASED_SHAFT => Kind::BrassEncasedShaft,
                ENCASED_LARGE_COGWHEEL => Kind::EncasedLargeCogwheel,
                BRASS_ENCASED_LARGE_COGWHEEL => Kind::BrassEncasedLargeCogwheel,
                ENCASED_COGWHEEL => Kind::EncasedCogwheel,
                BRASS_ENCASED_COGWHEEL => Kind::BrassEncasedCogwheel,
                METAL_GIRDER_ENCASED_SHAFT => Kind::MetalGirderEncasedShaft,
                _ => Kind::Cogwheel,
            },
            axis: axis_of(&get),
        },
        CLUTCH | GEARSHIFT => {
            let kind = match (name, powered) {
                (CLUTCH, true) => Kind::ClutchPowered,
                (CLUTCH, false) => Kind::Clutch,
                (_, true) => Kind::GearshiftPowered,
                (_, false) => Kind::Gearshift,
            };
            Node {
                pos: [0, 0, 0],
                kind,
                axis: axis_of(&get),
            }
        }
        GEARBOX => Node {
            pos: [0, 0, 0],
            kind: Kind::Gearbox,
            axis: axis_of(&get),
        },
        BELT => Node {
            pos: [0, 0, 0],
            kind: Kind::Belt,
            axis: axis_of(&get),
        },
        CHAIN_DRIVE => Node {
            pos: [0, 0, 0],
            kind: Kind::ChainDrive,
            axis: axis_of(&get),
        },
        CHAIN_GEARSHIFT => Node {
            pos: [0, 0, 0],
            kind: if powered {
                Kind::ChainGearshiftPowered
            } else {
                Kind::ChainGearshift
            },
            axis: axis_of(&get),
        },
        SEQUENCED_GEARSHIFT => Node {
            pos: [0, 0, 0],
            // Gate-derived mode map over the jar's state 0..5 (see gate log):
            // 0 forward, 1 reversed, 2 double-forward, 3 double-reversed,
            // 4/5 alias 0/1.
            kind: match seq_state % 4 {
                1 => Kind::SequencedReverse,
                2 => Kind::SequencedFastForward,
                3 => Kind::SequencedFastReverse,
                _ => Kind::SequencedForward,
            },
            axis: axis_of(&get),
        },
        WATER_WHEEL => Node {
            pos: [0, 0, 0],
            // Provisional: read_live upgrades this to WaterWheel when a
            // flowing neighbour is found.
            kind: Kind::WaterWheelStill,
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        LARGE_WATER_WHEEL => {
            // The 3x3 frame's filler states are not kinetic nodes; only the
            // extension=false controller participates (read_live decides
            // whether it is a source).
            if get("extension") == "true" {
                return None;
            }
            Node {
                pos: [0, 0, 0],
                kind: Kind::LargeWaterWheelStill,
                axis: axis_of(&get),
            }
        }
        WATER_WHEEL_STRUCTURE => return None,
        SPEEDOMETER | STRESSOMETER => Node {
            pos: [0, 0, 0],
            kind: Kind::Gauge,
            // The gauge couples to the shaft on its facing axis (the shaft
            // side); `axis_along_first` only orients the dial in this port.
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        HAND_CRANK => Node {
            pos: [0, 0, 0],
            // Provisional: read_live upgrades this to HandCrank while the
            // glue's crank window holds it (the window is memory, not a
            // block property).
            kind: Kind::HandCrankIdle,
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        MILLSTONE => Node {
            pos: [0, 0, 0],
            // The millstone's grinding stone turns around the vertical axis;
            // a cogwheel meshes it from the side (jar ponder text_2).
            kind: Kind::Millstone,
            axis: Axis::Y,
        },
        PRESS => Node {
            pos: [0, 0, 0],
            // Driven from its back along the facing axis (like the saw): a
            // terminal that presses but drives nothing onward.
            kind: Kind::Press,
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        CRUSHING_WHEEL => Node {
            pos: [0, 0, 0],
            // Driven coaxially along its axis: a terminal that crushes but
            // drives nothing onward.
            kind: Kind::CrushingWheel,
            axis: axis_of(&get),
        },
        ENCASED_FAN => Node {
            pos: [0, 0, 0],
            kind: Kind::Fan,
            // The fan turns around its facing axis: the shaft at its back is
            // coaxial with the airflow.
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        MECHANICAL_SAW => Node {
            pos: [0, 0, 0],
            // The saw is driven coaxially from its back, along the facing
            // axis, like the fan: the blade points at `facing`.
            kind: Kind::Saw,
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        MECHANICAL_DRILL => Node {
            pos: [0, 0, 0],
            // The drill is driven coaxially from its back along the facing
            // axis, like the saw: the bit points at `facing`.
            kind: Kind::Drill,
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        DEPLOYER => Node {
            pos: [0, 0, 0],
            // Driven from its back along the facing axis (like the saw) and
            // reaching two cells ahead: a terminal.
            kind: Kind::Deployer,
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        BASIN => Node {
            pos: [0, 0, 0],
            // Driven from its back along the facing axis (like the press): a
            // terminal that mixes but drives nothing onward.
            kind: Kind::Basin,
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        MIXER => Node {
            pos: [0, 0, 0],
            // Driven from above along its axis (the jar's mixer shaft is on
            // its top face): a terminal that mixes the basin below it but
            // drives nothing onward.
            kind: Kind::Mixer,
            axis: axis_of(&get),
        },
        WEIGHTED_EJECTOR => Node {
            pos: [0, 0, 0],
            // Driven coaxially from its back along its facing axis (like the
            // drill): a terminal that charges from rotational force and
            // launches held items to the block in front, driving nothing onward.
            kind: Kind::WeightedEjector,
            axis: match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            },
        },
        MOTOR => {
            let axis = match get("facing").as_str() {
                "east" | "west" => Axis::X,
                "up" | "down" => Axis::Y,
                _ => Axis::Z,
            };
            Node {
                pos: [0, 0, 0],
                kind: Kind::Motor,
                axis,
            }
        }
        _ => return None,
    };
    Some(Live {
        name: name.to_owned(),
        node,
        speed,
        head,
        powered,
        seq_state,
    })
}

/// Whether a block-state string is flowing water: `minecraft:water[level=N]`
/// with N>=1 (level 0 is a still source block). Recorded simplification of
/// the upstream per-face current weighing: any flowing neighbour counts.
fn is_flowing_water(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("minecraft:water[") else {
        return false;
    };
    let Some(level) = rest
        .strip_prefix("level=")
        .and_then(|r| r.split([',', ']']).next())
        .and_then(|n| n.parse::<u32>().ok())
    else {
        return false;
    };
    level >= 1
}

fn read_live(
    host: &dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    cranking: &HashSet<[i32; 3]>,
) -> Option<Live> {
    let state = level.block_state(host, pos)?;
    let text = host.block_state_string(state)?;
    parse_state(&text).map(|mut live| {
        live.node.pos = pos;
        if live.name == HAND_CRANK {
            // A crank in its window is a source; outside it, an ordinary
            // pass-through block (the still-wheel shape).
            live.node.kind = if cranking.contains(&pos) {
                Kind::HandCrank
            } else {
                Kind::HandCrankIdle
            };
        }
        if live.name == WATER_WHEEL {
            // A wheel is a source only beside flowing water (live fluid
            // read, every solve — placing/removing water re-solves via the
            // block_changed water branch).
            for dir in DIRS {
                let at = [pos[0] + dir[0], pos[1] + dir[1], pos[2] + dir[2]];
                let Some(nstate) = level.block_state(host, at) else {
                    continue;
                };
                let Some(ntext) = host.block_state_string(nstate) else {
                    continue;
                };
                if is_flowing_water(&ntext) {
                    live.node.kind = Kind::WaterWheel;
                    break;
                }
            }
        }
        if live.name == LARGE_WATER_WHEEL {
            // The controller is a source only in a complete 3x3 frame beside
            // flowing water (jar ponder: force from adjacent currents, extra
            // sides add nothing). An incomplete frame or still water leaves it
            // a pass-through, exactly like the still small wheel.
            let formed = plane_offsets(live.node.axis).into_iter().all(|off| {
                level
                    .block_state(host, add(pos, off))
                    .and_then(|s| host.block_state_string(s))
                    .is_some_and(|t| is_wheel_extension(&t))
            });
            if formed && frame_has_flowing_water(host, level, pos, live.node.axis) {
                live.node.kind = Kind::LargeWaterWheel;
            }
        }
        live
    })
}

/// `a + b`, the small vector helper the frame walks use.
fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The eight cells of the 3x3 frame around a large-wheel controller, in the
/// plane perpendicular to its rotation `axis` (gametest structure layout: the
/// frame is one block thick around the controller).
fn plane_offsets(axis: Axis) -> [[i32; 3]; 8] {
    let [a, b] = axis.perpendicular();
    let (sa, sb) = (a.step(), b.step());
    let mut out = [[0_i32; 3]; 8];
    let mut i = 0;
    for da in [-1, 0, 1] {
        for db in [-1, 0, 1] {
            if da == 0 && db == 0 {
                continue;
            }
            out[i] = [
                sa[0] * da + sb[0] * db,
                sa[1] * da + sb[1] * db,
                sa[2] * da + sb[2] * db,
            ];
            i += 1;
        }
    }
    out
}

/// Whether a block-state string is part of a large wheel's frame: the
/// invisible structure filler (upstream's placed extension block) or the
/// large wheel's own `extension=true` state.
fn is_wheel_extension(text: &str) -> bool {
    let (name, props) = text.split_once('[').unwrap_or((text, ""));
    name == WATER_WHEEL_STRUCTURE || (name == LARGE_WATER_WHEEL && props.contains("extension=true"))
}

/// Whether flowing water touches any cell of the large wheel's 3x3 frame.
/// Recorded simplification of the upstream per-face current weighing: any
/// flowing neighbour of any frame cell counts, once (ponder text_2: covering
/// additional sides does not improve the output).
fn frame_has_flowing_water(
    host: &dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    axis: Axis,
) -> bool {
    let cells = std::iter::once([0, 0, 0]).chain(plane_offsets(axis));
    for cell in cells {
        let at = add(pos, cell);
        for dir in DIRS {
            let Some(state) = level.block_state(host, add(at, dir)) else {
                continue;
            };
            let Some(text) = host.block_state_string(state) else {
                continue;
            };
            if is_flowing_water(&text) {
                return true;
            }
        }
    }
    false
}

const DIRS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// Collects the kinetic network touching `seed` from the level in place. The
/// seed itself may already be gone (a cut shaft): its immediate neighbours are
/// still read, so both subnetworks it used to join get re-solved — the motor
/// side keeps its speed, the orphaned side drains to `stop`. Air beyond the
/// seed is never walked through.
fn collect_network(
    host: &dyn ServerHost,
    level: LevelRef,
    seed: [i32; 3],
    cranking: &HashSet<[i32; 3]>,
) -> Vec<Live> {
    let mut seen: HashMap<[i32; 3], Live> = HashMap::new();
    let mut visited: HashSet<[i32; 3]> = HashSet::new();
    let mut queue: VecDeque<[i32; 3]> = VecDeque::new();
    visited.insert(seed);
    queue.push_back(seed);
    if let Some(live) = read_live(host, level, seed, cranking) {
        seen.insert(seed, live);
    }
    while let Some(pos) = queue.pop_front() {
        if seen.len() >= MAX_NODES {
            break;
        }
        for dir in DIRS {
            let at = [pos[0] + dir[0], pos[1] + dir[1], pos[2] + dir[2]];
            if visited.contains(&at) {
                continue;
            }
            visited.insert(at);
            if let Some(live) = read_live(host, level, at, cranking) {
                seen.insert(at, live);
                queue.push_back(at);
            }
        }
    }
    let mut lives: Vec<Live> = seen.into_values().collect();
    lives.sort_by_key(|live| live.node.pos);
    lives
}

/// Solves a collected network and writes each block's speed class back,
/// returning the solved RPM per position.
fn solve_and_write(host: &mut dyn ServerHost, lives: &[Live]) -> HashMap<[i32; 3], i64> {
    let nodes: Vec<Node> = lives.iter().map(|live| live.node).collect();
    let speeds = runtime::solve(&nodes);
    let mut by_pos = HashMap::new();
    for (live, rpm) in lives.iter().zip(speeds.iter()) {
        let class = runtime::speed_class(*rpm);
        if live.speed != class {
            host.set_block_property(live.node.pos, "speed", class);
        }
        if live.name == MIXER {
            // The mixer head's pose mirrors its drive: the jar turns the head
            // continuously, a block state can only select the static pose.
            let head = runtime::head_pose(*rpm).as_str();
            if live.head != head {
                host.set_block_property(live.node.pos, "head", head);
            }
        }
        by_pos.insert(live.node.pos, *rpm);
    }
    by_pos
}

/// Fills a newly placed large-wheel controller's 3x3 frame with the
/// invisible structure block when every frame cell is free (or already an
/// extension). An obstructed frame is left alone: the controller stays an
/// unformed pass-through (recorded deviation: upstream refuses the placement
/// instead).
fn fill_frame(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    let Some(state) = level.block_state(host, pos) else {
        return;
    };
    let Some(text) = host.block_state_string(state) else {
        return;
    };
    let Some(live) = parse_state(&text) else {
        return;
    };
    if live.name != LARGE_WATER_WHEEL {
        return;
    }
    let mut missing = Vec::new();
    for off in plane_offsets(live.node.axis) {
        let at = add(pos, off);
        let Some(state) = level.block_state(host, at) else {
            return;
        };
        let Some(text) = host.block_state_string(state) else {
            return;
        };
        if is_wheel_extension(&text) {
            continue;
        }
        let name = text.split('[').next().unwrap_or(&text);
        if name == "minecraft:air" || name == "minecraft:cave_air" || name == "minecraft:void_air" {
            missing.push(at);
        } else {
            // Obstructed: no frame, so the controller stays unformed.
            return;
        }
    }
    if missing.is_empty() {
        return;
    }
    let Some(extension) = host.block_state_id(WATER_WHEEL_STRUCTURE) else {
        return;
    };
    for at in missing {
        let _ = level.set_block(
            host,
            at,
            extension,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        );
    }
}

/// Clears the frame blocks left around a removed large-wheel controller. The
/// controller's axis is gone with it, so a 3x3x3 scan removes any of the
/// mod's own frame blocks nearby (they drop nothing).
fn clear_frame(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let at = add(pos, [dx, dy, dz]);
                let Some(state) = level.block_state(host, at) else {
                    continue;
                };
                let Some(text) = host.block_state_string(state) else {
                    continue;
                };
                if is_wheel_extension(&text) {
                    level.remove_block(host, at, false);
                }
            }
        }
    }
}

/// Encases a clicked plain shaft in a metal girder: the shaft becomes the
/// girder encased shaft (same axis and speed class, braces off) and one
/// girder leaves the selected hotbar slot. The jar ships no item for the
/// encased shaft and its loot returns girder + shaft, so this is the port's
/// acquisition rule; the upstream interaction is code-side and was not read.
fn encase_shaft(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    live: &Live,
    event: &RightClickBlockEvent<'_>,
) -> bool {
    let Some(clicked) = event.click.stack else {
        return false;
    };
    if clicked.item().id(&*host) != METAL_GIRDER {
        return false;
    }
    let Some(player) = host.player(event.click.player) else {
        return false;
    };
    let Some(slot) = player.selected_slot(&*host) else {
        return false;
    };
    let Ok(slot) = u32::try_from(slot) else {
        return false;
    };
    let Some(slots) = player.inventory_slots(&*host) else {
        return false;
    };
    let Some((_, held)) = slots.into_iter().find(|(index, _)| *index == slot) else {
        return false;
    };
    if player
        .set_inventory_slot(host, slot, held.shrink(1))
        .is_err()
    {
        return false;
    }
    let axis = match live.node.axis {
        Axis::X => "x",
        Axis::Y => "y",
        Axis::Z => "z",
    };
    let speed = if live.speed.is_empty() {
        "stop"
    } else {
        live.speed.as_str()
    };
    let state_text =
        format!("{METAL_GIRDER_ENCASED_SHAFT}[axis={axis},bottom=false,speed={speed},top=false]");
    let Some(state) = host.block_state_id(&state_text) else {
        return false;
    };
    matches!(
        level.set_block(
            host,
            pos,
            state,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        ),
        Ok(true)
    )
}

/// Whether the kinetic block at `pos` is driven (its solved speed class is not
/// `stop`): the machine tick's rotation gate.
fn rotating_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    read_live(host, level, pos, &HashSet::new())
        .is_some_and(|live| !live.speed.is_empty() && live.speed != "stop")
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Declare the millstone's block entity type and container, and attach
    /// its part; the same for the encased fan's block entity (no container).
    /// The declaration owns the type id and the game creates the entity for
    /// the block it is held by.
    fn register(&self, r: &mut dyn Registrar, context: &RegistrationContext) {
        machine::register(r, context);
        machine::register_press(r, context);
        machine::register_crushing_wheel(r, context);
        machine::register_basin(r, context);
        machine::register_burner(r, context);
        machine::register_fan(r, context);
        machine::register_saw(r, context);
        machine::register_drill(r, context);
        machine::register_deployer(r, context);
        machine::register_depot(r, context);
        machine::register_weighted_ejector(r, context);
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.push(Command::new(
            "crb speed <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "crb stress <x:integer> <y:integer> <z:integer>",
        ));
        event
            .commands
            .push(Command::new("crb fan <x:integer> <y:integer> <z:integer>"));
        event.commands.push(Command::new(
            "crb basin <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "crb burner <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "crb deployer <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "crb deployer mode <x:integer> <y:integer> <z:integer> <mode:string>",
        ));
        event.commands.push(Command::new(
            "crb deployer filter <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "crb ejector <x:integer> <y:integer> <z:integer>",
        ));
    }

    /// A committed block change: seed a re-solve at the next pass from this
    /// position. Other blocks' changes are ignored.
    fn block_changed(&self, level: &dyn LevelHost, event: &mut BlockChangedEvent) {
        let new_name = level.state_block(event.new).unwrap_or_default();
        let old_name = level.state_block(event.old).unwrap_or_default();
        let ours = |name: &str| OURS.contains(&name);
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let dimension = event.dimension.key();
        {
            let mut core = self.core();
            if ours(new_name) || ours(old_name) {
                core.dirty.insert((dimension, pos));
            }
            // A placed controller owes its 3x3 frame at the next pass; a
            // removed one leaves its frame to clear.
            if new_name == LARGE_WATER_WHEEL && old_name != LARGE_WATER_WHEEL {
                core.pending_fill.insert((dimension, pos));
            }
            if old_name == LARGE_WATER_WHEEL && new_name != LARGE_WATER_WHEEL {
                core.pending_clear.insert((dimension, pos));
            }
        }
        // Water placing/removing beside a wheel changes whether it sources,
        // and a frame block can stand between the water and the controller:
        // seed every wheel controller within the frame's reach.
        let wheel_affecting = |name: &str| {
            name == WATER
                || name == WATER_WHEEL
                || name == LARGE_WATER_WHEEL
                || name == WATER_WHEEL_STRUCTURE
        };
        if wheel_affecting(new_name) || wheel_affecting(old_name) {
            self.seed_wheels_near(level, dimension, pos);
        }
    }

    /// Start of a running server tick: a new world epoch drops every tracked
    /// motor from the closed world.
    fn server_tick(&self, _host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        let ServerTickPhase::ServerTickStart {
            world_running: true,
        } = event.phase
        else {
            return;
        };
        let epoch = event.context.epoch;
        let mut core = self.core();
        if core.epoch != Some(epoch) {
            core.epoch = Some(epoch);
            core.dirty.clear();
            core.pending_fill.clear();
            core.pending_clear.clear();
            core.cranking.clear();
        }
        // A crank window ticks down once per server tick; an expiry seeds one
        // settle pass so its network drains back to stop.
        let mut expired = Vec::new();
        for (key, remaining) in core.cranking.iter_mut() {
            *remaining = remaining.saturating_sub(1);
            if *remaining == 0 {
                expired.push(*key);
            }
        }
        for key in expired {
            core.cranking.remove(&key);
            core.dirty.insert(key);
        }
    }

    /// After this level's tick pass, with the level in place: re-solve every
    /// tracked motor network in it and write the speed classes.
    fn level_tick_post(&self, host: HostSide<'_>, event: &mut LevelTickPostEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        let Some(dimension_id) = event.level.dimension().id(&*host) else {
            return;
        };
        let Ok(dimension) = LevelKey::parse(&dimension_id) else {
            return;
        };
        // Multi-block frame first: a placed controller's frame is filled and
        // a removed one's frame cleared before this pass solves.
        let (fills, clears) = {
            let mut core = self.core();
            let take = |set: &mut HashSet<(LevelKey, [i32; 3])>| -> Vec<[i32; 3]> {
                let taken: Vec<[i32; 3]> = set
                    .iter()
                    .filter(|(dim, _)| dim == &dimension)
                    .map(|(_, pos)| *pos)
                    .collect();
                for pos in &taken {
                    set.remove(&(dimension, *pos));
                }
                taken
            };
            let fills = take(&mut core.pending_fill);
            let clears = take(&mut core.pending_clear);
            (fills, clears)
        };
        for pos in clears {
            clear_frame(&mut *host, event.level, pos);
        }
        for pos in fills {
            fill_frame(&mut *host, event.level, pos);
        }
        let seeds: Vec<[i32; 3]> = {
            let mut core = self.core();
            let taken: Vec<[i32; 3]> = core
                .dirty
                .iter()
                .filter(|(dim, _)| dim == &dimension)
                .map(|(_, pos)| *pos)
                .collect();
            for pos in &taken {
                core.dirty.remove(&(dimension, *pos));
            }
            taken
        };
        let cranking: HashSet<[i32; 3]> = {
            let core = self.core();
            core.cranking
                .keys()
                .filter(|(dim, _)| dim == &dimension)
                .map(|(_, pos)| *pos)
                .collect()
        };
        if seeds.is_empty() {
            return;
        }
        for seed in seeds {
            // Our own speed writes re-enter block_changed and seed one settle
            // pass, which then writes nothing (every class already matches)
            // and the loop ends. A seed whose block is gone solves nothing.
            let lives = collect_network(&*host, event.level, seed, &cranking);
            if !lives.is_empty() {
                solve_and_write(&mut *host, &lives);
            }
        }
    }

    /// A right click on a clutch or gearshift toggles its `powered`
    /// property and seeds a re-solve, so the downstream shaft reads `stop`
    /// (clutch) or reversed (gearshift) on the next pass. Any other block —
    /// including our own shafts, motors and gearboxes — is left alone.
    fn right_click_block(&self, host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        if event.cancelled {
            return Flow::Continue;
        }
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        // The event hears a click once per hand; toggling on both would
        // flip powered twice and net to no change (observed in probe).
        if event.click.hand != Hand::Main {
            return Flow::Continue;
        }
        let pos = event.click.pos;
        let dimension = event.click.dimension.key();
        let Some(level) = host.level(dimension.id()) else {
            return Flow::Continue;
        };
        let cranking: HashSet<[i32; 3]> = {
            let core = self.core();
            core.cranking
                .keys()
                .filter(|(dim, _)| dim == &dimension)
                .map(|(_, pos)| *pos)
                .collect()
        };
        // The blaze burner is not a kinetic node, so it is dispatched before
        // the solver read: a fuel click or a take.
        let clicked = level
            .block_state(&*host, pos)
            .and_then(|state| host.block_state_string(state));
        if clicked.as_deref().map(block_name) == Some(BLAZE_BURNER)
            && machine::click_burner(host, level, pos, event)
        {
            return Flow::Cancel;
        }
        // The depot is a stationary item holder, not a kinetic node, so it is
        // dispatched before the solver read.
        if clicked.as_deref().map(block_name) == Some(DEPOT)
            && machine::click_depot(host, level, pos, event)
        {
            return Flow::Cancel;
        }
        let Some(live) = read_live(&*host, level, pos, &cranking) else {
            return Flow::Continue;
        };
        if live.name == HAND_CRANK {
            // Each click refreshes the turn window; the next pass re-solves
            // with the crank as a source and the expiry drains it again.
            let mut core = self.core();
            core.cranking.insert((dimension, pos), CRANK_TICKS);
            core.dirty.insert((dimension, pos));
            return Flow::Cancel;
        }
        if live.name == SHAFT && encase_shaft(host, level, pos, &live, event) {
            self.core().dirty.insert((dimension, pos));
            return Flow::Cancel;
        }
        if live.name == MILLSTONE && machine::click(host, level, pos, event) {
            return Flow::Cancel;
        }
        if live.name == PRESS && machine::click_press(host, level, pos, event) {
            return Flow::Cancel;
        }
        if live.name == CRUSHING_WHEEL && machine::click_crushing_wheel(host, level, pos, event) {
            return Flow::Cancel;
        }
        if live.name == BASIN && machine::click_basin(host, level, pos, event) {
            return Flow::Cancel;
        }
        if live.name == DEPLOYER && machine::click_deployer(host, level, pos, event) {
            return Flow::Cancel;
        }
        if live.name == MECHANICAL_SAW && machine::click_saw(host, level, pos, event) {
            return Flow::Cancel;
        }
        if live.name == MECHANICAL_DRILL && machine::click_drill(host, level, pos, event) {
            return Flow::Cancel;
        }
        if live.name == WEIGHTED_EJECTOR && machine::click_weighted_ejector(host, level, pos, event)
        {
            return Flow::Cancel;
        }
        if !matches!(
            live.node.kind,
            Kind::Clutch
                | Kind::ClutchPowered
                | Kind::Gearshift
                | Kind::GearshiftPowered
                | Kind::ChainGearshift
                | Kind::ChainGearshiftPowered
                | Kind::SequencedForward
                | Kind::SequencedReverse
                | Kind::SequencedFastForward
                | Kind::SequencedFastReverse
        ) {
            return Flow::Continue;
        }
        if matches!(
            live.node.kind,
            Kind::SequencedForward
                | Kind::SequencedReverse
                | Kind::SequencedFastForward
                | Kind::SequencedFastReverse
        ) {
            // Pulse: advance the instruction mode 0->1->2->3->0 (upstream a
            // redstone signal starts/advances the configured sequence).
            let next = (live.seq_state + 1) % 4;
            host.set_block_property(pos, "state", &next.to_string());
            self.core().dirty.insert((dimension, pos));
            return Flow::Cancel;
        }
        host.set_block_property(pos, "powered", if live.powered { "false" } else { "true" });
        self.core().dirty.insert((dimension, pos));
        Flow::Cancel
    }

    /// A hopper is about to move one item between containers: a deployer's
    /// filter lets only non-matching items out (jar ponder text_15), refusing
    /// the extraction of a matching one. Every other move is untouched.
    fn inventory_move_item(&self, host: &dyn Host, event: &mut InventoryMoveItemEvent<'_>) -> Flow {
        if machine::deployer_extract_refused(host, event.source, event.item) {
            event.cancelled = true;
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// `/crb speed <x> <y> <z>`: the exact solved readout for one position in
    /// the acting player's level. `/crb stress <x> <y> <z>` answers the same
    /// for a stressometer: its network's rpm and summed source capacity (no
    /// landed consumer takes stress, so used is 0). `/crb fan <x> <y> <z>`
    /// reads an encased fan's saved processing progress and target.
    /// `/crb basin <x> <y> <z>` reads a basin's tank and mixing progress. An
    /// unknown or non-kinetic block is refused by name, never answered with a
    /// guessed value.
    fn player_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerCommandEvent<'_>,
    ) -> Flow {
        let words: Vec<&str> = event.command.split_whitespace().collect();
        if let ["crb", "deployer", "filter", x, y, z] = words.as_slice() {
            let parsed = (x.parse::<i32>(), y.parse::<i32>(), z.parse::<i32>());
            let (Ok(x), Ok(y), Ok(z)) = parsed else {
                let reply = "crb deployer filter needs x y z";
                event.replies.push(Text::literal(reply));
                return Flow::Cancel;
            };
            let Some(player) = host.player(event.player) else {
                return Flow::Cancel;
            };
            // The filter copies the held stack, like the in-world value box:
            // an empty hand clears it.
            let held = player
                .selected_slot(&*host)
                .and_then(|slot| u32::try_from(slot).ok())
                .and_then(|slot| {
                    player
                        .inventory_slots(&*host)?
                        .into_iter()
                        .find(|(index, _)| *index == slot)
                        .map(|(_, stack)| stack)
                })
                .filter(|stack| stack.count() > 0);
            let Some(level) = player.level(&*host) else {
                return Flow::Cancel;
            };
            let reply = machine::set_deployer_filter(&mut *host, level, [x, y, z], held);
            event.replies.push(Text::literal(reply));
            return Flow::Cancel;
        }
        if let ["crb", "deployer", "mode", x, y, z, mode] = words.as_slice() {
            let parsed = (x.parse::<i32>(), y.parse::<i32>(), z.parse::<i32>());
            let (Ok(x), Ok(y), Ok(z)) = parsed else {
                let reply = "crb deployer mode needs x y z <mode>";
                event.replies.push(Text::literal(reply));
                return Flow::Cancel;
            };
            let Some(mode) = runtime::DeployerMode::parse(mode) else {
                let reply = format!("crb_deployer_mode refused: unknown mode {mode}");
                event.replies.push(Text::literal(reply));
                return Flow::Cancel;
            };
            let Some(player) = host.player(event.player) else {
                return Flow::Cancel;
            };
            let Some(level) = player.level(&*host) else {
                return Flow::Cancel;
            };
            let reply = machine::set_deployer_mode(&mut *host, level, [x, y, z], mode);
            event.replies.push(Text::literal(reply));
            return Flow::Cancel;
        }
        let ["crb", verb, x, y, z] = words.as_slice() else {
            return Flow::Continue;
        };
        if ![
            "speed", "stress", "fan", "deployer", "basin", "burner", "ejector",
        ]
        .contains(verb)
        {
            return Flow::Continue;
        }
        let (Ok(x), Ok(y), Ok(z)) = (x.parse::<i32>(), y.parse::<i32>(), z.parse::<i32>()) else {
            event
                .replies
                .push(Text::literal(format!("crb {verb} needs x y z")));
            return Flow::Cancel;
        };
        let pos = [x, y, z];
        let Some(player) = host.player(event.player) else {
            return Flow::Cancel;
        };
        let Some(level) = player.level(&*host) else {
            return Flow::Cancel;
        };
        if *verb == "fan" {
            let name = level
                .block_state(&*host, pos)
                .and_then(|state| host.block_state_string(state));
            if name.as_deref().map(block_name) != Some(ENCASED_FAN) {
                event.replies.push(Text::literal(format!(
                    "crb_fan refused: no encased fan at {x} {y} {z}"
                )));
                return Flow::Cancel;
            }
            let saved = Tag::Compound(
                host.block_entity(level, pos)
                    .and_then(|entity| entity.data(&*host))
                    .unwrap_or_default(),
            );
            let progress = match saved.get("Progress") {
                Some(Tag::Int(progress)) => *progress,
                _ => 0,
            };
            let target = match saved.get("Target") {
                Some(Tag::String(target)) => target.to_string_lossy(),
                _ => "none".to_owned(),
            };
            event.replies.push(Text::literal(format!(
                "crb_fan {} at {x} {y} {z} progress={progress} target={target}",
                ENCASED_FAN
            )));
            return Flow::Cancel;
        }
        if *verb == "deployer" {
            match machine::deployer_readout(&mut *host, level, pos) {
                Some(reply) => event.replies.push(Text::literal(reply)),
                None => event.replies.push(Text::literal(format!(
                    "crb_deployer refused: no deployer at {x} {y} {z}"
                ))),
            }
            return Flow::Cancel;
        }
        if *verb == "basin" {
            match machine::basin_readout(&mut *host, level, pos) {
                Some(reply) => event.replies.push(Text::literal(reply)),
                None => event.replies.push(Text::literal(format!(
                    "crb_basin refused: no basin at {x} {y} {z}"
                ))),
            }
            return Flow::Cancel;
        }
        if *verb == "burner" {
            match machine::burner_readout(&mut *host, level, pos) {
                Some(reply) => event.replies.push(Text::literal(reply)),
                None => event.replies.push(Text::literal(format!(
                    "crb_burner refused: no blaze burner at {x} {y} {z}"
                ))),
            }
            return Flow::Cancel;
        }
        if *verb == "ejector" {
            match machine::ejector_readout(&mut *host, level, pos) {
                Some(reply) => event.replies.push(Text::literal(reply)),
                None => event.replies.push(Text::literal(format!(
                    "crb_ejector refused: no weighted ejector at {x} {y} {z}"
                ))),
            }
            return Flow::Cancel;
        }
        let dimension = level
            .dimension()
            .id(&*host)
            .and_then(|id| LevelKey::parse(&id).ok());
        let cranking: HashSet<[i32; 3]> = match dimension {
            Some(dimension) => {
                let core = self.core();
                core.cranking
                    .keys()
                    .filter(|(dim, _)| dim == &dimension)
                    .map(|(_, pos)| *pos)
                    .collect()
            }
            None => HashSet::new(),
        };
        let Some(live) = read_live(&*host, level, pos, &cranking) else {
            event.replies.push(Text::literal(format!(
                "crb_{verb} refused: no kinetic block at {x} {y} {z}"
            )));
            return Flow::Cancel;
        };
        let lives = collect_network(&*host, level, pos, &cranking);
        let nodes: Vec<Node> = lives.iter().map(|l| l.node).collect();
        let speeds = runtime::solve(&nodes);
        let index = lives.iter().position(|l| l.node.pos == pos);
        let rpm = index.map(|i| speeds[i]).unwrap_or(0);
        if *verb == "stress" {
            if live.name != STRESSOMETER {
                event.replies.push(Text::literal(format!(
                    "crb_stress refused: no stressometer at {x} {y} {z}"
                )));
                return Flow::Cancel;
            }
            let capacity = index
                .map(|i| runtime::network_capacity(&nodes, i))
                .unwrap_or(0);
            event.replies.push(Text::literal(format!(
                "crb_stress {} at {x} {y} {z} rpm={rpm} capacity={capacity} used=0 remaining={capacity}",
                live.name
            )));
            return Flow::Cancel;
        }
        event.replies.push(Text::literal(format!(
            "crb_speed {} at {x} {y} {z} rpm={rpm} class={}",
            live.name,
            runtime::speed_class(rpm)
        )));
        Flow::Cancel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shaft_state_parses_axis_and_speed() {
        let live = parse_state("create_reborn:shaft[axis=x,speed=fwd]").expect("kinetic");
        assert_eq!(live.name, SHAFT);
        assert_eq!(live.node.kind, Kind::Shaft);
        assert_eq!(live.node.axis, Axis::X);
        assert_eq!(live.speed, "fwd");
    }

    #[test]
    fn a_motor_state_derives_axis_from_facing() {
        let live =
            parse_state("create_reborn:creative_motor[facing=west,speed=stop,triggered=false]")
                .expect("kinetic");
        assert_eq!(live.node.kind, Kind::Motor);
        assert_eq!(live.node.axis, Axis::X);
    }

    #[test]
    fn a_powered_clutch_state_parses_powered() {
        let live =
            parse_state("create_reborn:clutch[axis=z,powered=true,speed=fwd]").expect("kinetic");
        assert_eq!(live.node.kind, Kind::ClutchPowered);
        assert_eq!(live.node.axis, Axis::Z);
        assert!(live.powered);
    }

    #[test]
    fn an_unpowered_gearshift_state_parses_unpowered() {
        let live = parse_state("create_reborn:gearshift[axis=x,powered=false,speed=stop]")
            .expect("kinetic");
        assert_eq!(live.node.kind, Kind::Gearshift);
        assert!(!live.powered);
    }

    #[test]
    fn a_gearbox_state_parses_axis() {
        let live = parse_state("create_reborn:gearbox[axis=y,speed=rev]").expect("kinetic");
        assert_eq!(live.node.kind, Kind::Gearbox);
        assert_eq!(live.node.axis, Axis::Y);
    }

    #[test]
    fn a_belt_state_parses_run_axis() {
        let live = parse_state("create_reborn:belt[axis=z,speed=fwd]").expect("kinetic");
        assert_eq!(live.name, BELT);
        assert_eq!(live.node.kind, Kind::Belt);
        assert_eq!(live.node.axis, Axis::Z);
    }

    #[test]
    fn a_water_wheel_state_parses_facing_axis_still_by_default() {
        let live =
            parse_state("create_reborn:water_wheel[facing=east,speed=stop]").expect("kinetic");
        assert_eq!(live.node.kind, Kind::WaterWheelStill);
        assert_eq!(live.node.axis, Axis::X);
    }

    #[test]
    fn flowing_water_levels_parse() {
        assert!(is_flowing_water("minecraft:water[level=5]"));
        assert!(is_flowing_water("minecraft:water[level=1]"));
        assert!(!is_flowing_water("minecraft:water[level=0]"));
        assert!(!is_flowing_water("minecraft:stone"));
        assert!(!is_flowing_water("minecraft:flowing_water[level=3]"));
    }

    #[test]
    fn a_large_cogwheel_state_parses() {
        let live = parse_state("create_reborn:large_cogwheel[axis=z,speed=rev]").expect("kinetic");
        assert_eq!(live.name, LARGE_COGWHEEL);
        assert_eq!(live.node.kind, Kind::LargeCogwheel);
        assert_eq!(live.node.axis, Axis::Z);
    }

    #[test]
    fn an_encased_shaft_state_parses() {
        let live =
            parse_state("create_reborn:andesite_encased_shaft[axis=x,speed=fwd]").expect("kinetic");
        assert_eq!(live.name, "create_reborn:andesite_encased_shaft");
        assert_eq!(live.node.kind, Kind::EncasedShaft);
        assert_eq!(live.node.axis, Axis::X);
    }

    #[test]
    fn a_brass_encased_shaft_state_parses() {
        let live =
            parse_state("create_reborn:brass_encased_shaft[axis=z,speed=fwd]").expect("kinetic");
        assert_eq!(live.name, "create_reborn:brass_encased_shaft");
        assert_eq!(live.node.kind, Kind::BrassEncasedShaft);
        assert_eq!(live.node.axis, Axis::Z);
    }

    #[test]
    fn a_metal_girder_encased_shaft_state_parses() {
        let state =
            "create_reborn:metal_girder_encased_shaft[axis=x,bottom=false,speed=fwd,top=true]";
        let live = parse_state(state).expect("kinetic");
        assert_eq!(live.name, "create_reborn:metal_girder_encased_shaft");
        assert_eq!(live.node.kind, Kind::MetalGirderEncasedShaft);
        assert_eq!(live.node.axis, Axis::X);
    }

    #[test]
    fn a_metal_girder_state_is_not_kinetic() {
        // The girder is structural: no speed property, no solver node.
        let state = "create_reborn:metal_girder[bottom=false,top=false,x=true,z=false]";
        assert!(parse_state(state).is_none());
    }

    #[test]
    fn an_encased_large_cogwheel_state_parses() {
        let live =
            parse_state("create_reborn:andesite_encased_large_cogwheel[axis=x,bottom_shaft=true,speed=rev,top_shaft=false]")
                .expect("kinetic");
        assert_eq!(live.name, "create_reborn:andesite_encased_large_cogwheel");
        assert_eq!(live.node.kind, Kind::EncasedLargeCogwheel);
        assert_eq!(live.node.axis, Axis::X);
    }

    #[test]
    fn an_encased_cogwheel_state_parses() {
        let live = parse_state(
            "create_reborn:andesite_encased_cogwheel[axis=y,bottom_shaft=false,speed=fwd,top_shaft=true]",
        )
        .expect("kinetic");
        assert_eq!(live.name, "create_reborn:andesite_encased_cogwheel");
        assert_eq!(live.node.kind, Kind::EncasedCogwheel);
        assert_eq!(live.node.axis, Axis::Y);
    }

    #[test]
    fn a_brass_encased_cogwheel_state_parses() {
        let live = parse_state(
            "create_reborn:brass_encased_cogwheel[axis=z,bottom_shaft=true,speed=rev,top_shaft=true]",
        )
        .expect("kinetic");
        assert_eq!(live.name, "create_reborn:brass_encased_cogwheel");
        assert_eq!(live.node.kind, Kind::BrassEncasedCogwheel);
        assert_eq!(live.node.axis, Axis::Z);
    }

    #[test]
    fn a_powered_chain_gearshift_state_parses() {
        let live = parse_state(
            "create_reborn:adjustable_chain_gearshift[axis=z,axis_along_first=false,part=middle,powered=true,speed=fwd]",
        )
        .expect("kinetic");
        assert_eq!(live.name, "create_reborn:adjustable_chain_gearshift");
        assert_eq!(live.node.kind, Kind::ChainGearshiftPowered);
        assert_eq!(live.node.axis, Axis::Z);
        assert!(live.powered);
    }

    #[test]
    fn a_sequenced_gearshift_state_parses_mode() {
        let live = parse_state(
            "create_reborn:sequenced_gearshift[axis=x,speed=fwd,state=1,vertical=false]",
        )
        .expect("kinetic");
        assert_eq!(live.name, "create_reborn:sequenced_gearshift");
        assert_eq!(live.node.kind, Kind::SequencedReverse);
        assert_eq!(live.node.axis, Axis::X);
        assert_eq!(live.seq_state, 1);
    }

    #[test]
    fn a_vanilla_state_is_not_kinetic() {
        assert!(parse_state("minecraft:stone").is_none());
        assert!(parse_state("minecraft:oak_log[axis=y]").is_none());
    }

    #[test]
    fn a_speedometer_state_parses_facing_axis() {
        let live = parse_state(
            "create_reborn:speedometer[axis_along_first=false,facing=west,speed=fwd,triggered=false]",
        )
        .expect("kinetic");
        assert_eq!(live.name, SPEEDOMETER);
        assert_eq!(live.node.kind, Kind::Gauge);
        assert_eq!(live.node.axis, Axis::X);
    }

    #[test]
    fn a_stressometer_state_parses_facing_axis() {
        let live = parse_state(
            "create_reborn:stressometer[axis_along_first=true,facing=up,speed=stop,triggered=false]",
        )
        .expect("kinetic");
        assert_eq!(live.name, STRESSOMETER);
        assert_eq!(live.node.kind, Kind::Gauge);
        assert_eq!(live.node.axis, Axis::Y);
    }

    #[test]
    fn a_hand_crank_state_parses_facing_axis_idle_by_default() {
        // The block state alone never says a crank is turned: read_live
        // upgrades it from the glue's window.
        let live = parse_state("create_reborn:hand_crank[facing=west,speed=fwd]").expect("kinetic");
        assert_eq!(live.name, HAND_CRANK);
        assert_eq!(live.node.kind, Kind::HandCrankIdle);
        assert_eq!(live.node.axis, Axis::X);
        let up = parse_state("create_reborn:hand_crank[facing=up,speed=stop]").expect("kinetic");
        assert_eq!(up.node.axis, Axis::Y);
    }

    #[test]
    fn a_millstone_state_parses_the_vertical_terminal() {
        let live = parse_state("create_reborn:millstone[speed=rev]").expect("kinetic");
        assert_eq!(live.name, MILLSTONE);
        assert_eq!(live.node.kind, Kind::Millstone);
        assert_eq!(live.node.axis, Axis::Y);
        assert_eq!(live.speed, "rev");
    }

    #[test]
    fn a_mechanical_saw_state_parses_facing_axis() {
        let state = "create_reborn:mechanical_saw[facing=east,speed=fwd]";
        let live = parse_state(state).expect("kinetic");
        assert_eq!(live.name, MECHANICAL_SAW);
        assert_eq!(live.node.kind, Kind::Saw);
        assert_eq!(live.node.axis, Axis::X);
        assert_eq!(live.speed, "fwd");
        let up_state = "create_reborn:mechanical_saw[facing=up,speed=stop]";
        let up = parse_state(up_state).expect("kinetic");
        assert_eq!(up.node.axis, Axis::Y);
    }

    #[test]
    fn a_mechanical_drill_state_parses_facing_axis() {
        let state = "create_reborn:mechanical_drill[facing=east,speed=fwd]";
        let live = parse_state(state).expect("kinetic");
        assert_eq!(live.name, "create_reborn:mechanical_drill");
        assert_eq!(live.node.kind, Kind::Drill);
        assert_eq!(live.node.axis, Axis::X);
        assert_eq!(live.speed, "fwd");
        let up_state = "create_reborn:mechanical_drill[facing=up,speed=stop]";
        let up = parse_state(up_state).expect("kinetic");
        assert_eq!(up.node.axis, Axis::Y);
    }

    #[test]
    fn an_encased_fan_state_parses_facing_axis() {
        let live =
            parse_state("create_reborn:encased_fan[facing=east,speed=fwd]").expect("kinetic");
        assert_eq!(live.name, "create_reborn:encased_fan");
        assert_eq!(live.node.kind, Kind::Fan);
        assert_eq!(live.node.axis, Axis::X);
        assert_eq!(live.speed, "fwd");
        let up = parse_state("create_reborn:encased_fan[facing=up,speed=stop]").expect("kinetic");
        assert_eq!(up.node.axis, Axis::Y);
    }

    #[test]
    fn a_deployer_state_parses_facing_axis() {
        let live =
            parse_state("create_reborn:deployer[axis_along_first=false,facing=east,speed=fwd]")
                .expect("kinetic");
        assert_eq!(live.name, DEPLOYER);
        assert_eq!(live.node.kind, Kind::Deployer);
        assert_eq!(live.node.axis, Axis::X);
    }

    #[test]
    fn a_weighted_ejector_state_parses_facing_axis() {
        let live =
            parse_state("create_reborn:weighted_ejector[facing=east,speed=fwd]").expect("kinetic");
        assert_eq!(live.name, WEIGHTED_EJECTOR);
        assert_eq!(live.node.kind, Kind::WeightedEjector);
        assert_eq!(live.node.axis, Axis::X);
        let up =
            parse_state("create_reborn:weighted_ejector[facing=up,speed=stop]").expect("kinetic");
        assert_eq!(up.node.axis, Axis::Y);
    }
}
