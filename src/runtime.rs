//! Pure kinetic rules for Create Reborn slice 1: a motor seeds rotation, shafts
//! carry it straight along their axis, and two cogwheels meshing side by side
//! reverse it. No game types here — the glue reads block states into
//! [`Node`]s, calls [`solve`], and writes the resulting speed class back.

/// The direction a shaft or cogwheel spins around.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    /// The unit step along this axis in the positive direction.
    #[must_use]
    pub const fn step(self) -> [i32; 3] {
        match self {
            Axis::X => [1, 0, 0],
            Axis::Y => [0, 1, 0],
            Axis::Z => [0, 0, 1],
        }
    }

    /// The perpendicular axes, for mesh neighbours.
    #[must_use]
    pub const fn perpendicular(self) -> [Axis; 2] {
        match self {
            Axis::X => [Axis::Y, Axis::Z],
            Axis::Y => [Axis::X, Axis::Z],
            Axis::Z => [Axis::X, Axis::Y],
        }
    }

    /// Whether `dir` (a unit step) lies along this axis, either way round.
    #[must_use]
    pub const fn contains(self, dir: [i32; 3]) -> bool {
        match self {
            Axis::X => (dir[0] == 1 || dir[0] == -1) && dir[1] == 0 && dir[2] == 0,
            Axis::Y => dir[0] == 0 && (dir[1] == 1 || dir[1] == -1) && dir[2] == 0,
            Axis::Z => dir[0] == 0 && dir[1] == 0 && (dir[2] == 1 || dir[2] == -1),
        }
    }
}

/// One kinetic block in the solved network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub pos: [i32; 3],
    pub kind: Kind,
    pub axis: Axis,
}

/// Which kinetic part a [`Node`] is. The motor is the only source; shafts and
/// cogwheels only carry what reaches them. The slice-2 transforms sit inline
/// on a shaft line: a clutch breaks the straight connection while powered, a
/// gearshift reverses it while powered, and a gearbox relays rotation to
/// every face (straight and corner connections both reversed, per the jar's
/// ponder text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Shaft,
    Cogwheel,
    Motor,
    /// Inline clutch, unpowered: passes rotation straight through.
    Clutch,
    /// Inline clutch, powered: breaks the straight connection downstream.
    ClutchPowered,
    /// Inline gearshift, unpowered: passes rotation straight through.
    Gearshift,
    /// Inline gearshift, powered: reverses the straight transmission.
    GearshiftPowered,
    /// Corner relay: accepts rotation on any face, outputs reversed on all.
    Gearbox,
    /// A belt segment. Its `axis` is the belt's run direction (the line the
    /// belt travels along), not the rotation axis of the shafts it connects:
    /// shafts feed it from the side and it drives parallel shafts at its
    /// ends, all at identical speed and direction (jar ponder text).
    Belt,
    /// Water wheel beside flowing water: a rotation source like the motor,
    /// seeding the network at [`WHEEL_RPM`] (the glue decides flowing vs
    /// still from the neighbouring fluid, mirroring the clutch pair).
    WaterWheel,
    /// Water wheel with no flowing neighbour: inert as a source, but an
    /// ordinary pass-through block for rotation driven into it.
    WaterWheelStill,
    /// Large water wheel (the 3x3 frame's controller) beside flowing water:
    /// a rotation source at half the regular wheel's speed (jar ponder
    /// text_3), with the same one-block coaxial output.
    LargeWaterWheel,
    /// Large water wheel with no flowing neighbour or an incomplete frame:
    /// inert as a source, an ordinary pass-through block when driven.
    LargeWaterWheelStill,
    /// Large cogwheel: meshes like a cogwheel (perpendicular neighbour,
    /// same axis, reversed) but at half the plain cog's speed when driven
    /// by one — and double when driving one (size ratio).
    LargeCogwheel,
    /// A shaft in andesite casing: kinetically identical to a plain shaft
    /// (coaxial pass-through at identical speed); the casing is visual.
    EncasedShaft,
    /// A shaft in brass casing: kinetically identical to the andesite
    /// encased shaft (coaxial pass-through at identical speed).
    BrassEncasedShaft,
    /// A shaft inside a metal girder: kinetically identical to a plain shaft
    /// (coaxial pass-through at identical speed); the girder shell and its
    /// top/bottom braces are visual state.
    MetalGirderEncasedShaft,
    /// Large cogwheel in andesite casing: meshes as the large size class.
    EncasedLargeCogwheel,
    /// Large cogwheel in brass casing: meshes as the large size class.
    BrassEncasedLargeCogwheel,
    /// A cogwheel in andesite casing: meshes exactly like a plain cogwheel
    /// (same size class, one-block perpendicular adjacency, reversed).
    EncasedCogwheel,
    /// A cogwheel in brass casing: kinetically identical to the andesite
    /// encased cogwheel.
    BrassEncasedCogwheel,
    /// An encased chain-drive segment. Its `axis` is the chain run
    /// direction (like a belt segment); shafts feed it from the side and
    /// it relays identical speed/direction along the run.
    ChainDrive,
    /// Adjustable chain gearshift, unpowered: behaves exactly like a
    /// chain drive (jar ponder text).
    ChainGearshift,
    /// Adjustable chain gearshift, powered: doubles the speed transmitted
    /// onward along the run (right-click toggles, like clutch/gearshift).
    ChainGearshiftPowered,
    /// Sequenced gearshift in forward mode (state 0): passes straight
    /// transmission at input speed.
    SequencedForward,
    /// Sequenced gearshift in reversed mode (state 1): reverses straight
    /// transmission at input speed.
    SequencedReverse,
    /// Sequenced gearshift double-forward mode (state 2): transmits at
    /// double input speed.
    SequencedFastForward,
    /// Sequenced gearshift double-reversed mode (state 3): transmits at
    /// double input speed, reversed.
    SequencedFastReverse,
    /// A speedometer or stressometer: it couples to the shaft on its facing
    /// axis and reads the network's speed, but transmits nothing onward (a
    /// gauge is a terminal, not a shaft).
    Gauge,
    /// A hand crank a player is turning: a rotation source at [`CRANK_RPM`],
    /// the player-driven source beside the motor and the water wheels.
    HandCrank,
    /// A hand crank nobody is turning: inert as a source, but an ordinary
    /// pass-through block for rotation driven into it (like the still wheel).
    HandCrankIdle,
    /// A millstone: a terminal a cogwheel meshes from the side (jar ponder
    /// text_2) at the plain cog size class. It reads rotation and drives
    /// nothing onward; its block entity grinds items.
    Millstone,
    /// An encased fan: a terminal driven along its facing axis by a coaxial
    /// shaft. While it turns it blows entities along its facing (or draws
    /// them back when driven the other way) and processes items in that
    /// airflow once it has passed a catalyst block.
    Fan,
}

/// Speed a creative motor outputs, in RPM. Slice 1 has this one source speed;
/// the sign carries the direction.
pub const MOTOR_RPM: i64 = 32;

/// Speed a flowing water wheel outputs, in RPM. Deviation: upstream sources
/// differ per machine (large wheels run at half speed); this port's solver
/// has one source magnitude, so a wheel seeds at the motor speed.
pub const WHEEL_RPM: i64 = MOTOR_RPM;

/// Speed a flowing large water wheel outputs, in RPM: half the regular
/// wheel's (jar ponder text_3), the same magnitude rule the upstream source
/// applies to large wheels.
pub const LARGE_WHEEL_RPM: i64 = WHEEL_RPM / 2;

/// Speed a turned hand crank outputs, in RPM. Port constant: upstream's crank
/// speed lives in its Java code and is not read clean-room; this is the same
/// direct-drive magnitude as the motor.
pub const CRANK_RPM: i64 = MOTOR_RPM;

/// Stress capacity a rotation source contributes to its network, in stress
/// units (SU). These are port-defined constants: upstream's numbers live in
/// its Java code and are not read clean-room. They keep the ordering the jar's
/// ponder text states (a large water wheel has a substantially higher capacity
/// than a small one; a creative motor is a debug source above both) and are
/// this port's own, not upstream's.
pub const MOTOR_CAPACITY: i64 = 1024;
/// A small water wheel's stress capacity (see [`MOTOR_CAPACITY`]).
pub const WHEEL_CAPACITY: i64 = 256;
/// A large water wheel's stress capacity (see [`MOTOR_CAPACITY`]).
pub const LARGE_WHEEL_CAPACITY: i64 = 512;
/// A turned hand crank's stress capacity (see [`MOTOR_CAPACITY`]): one
/// player's effort, kept below the small wheel's.
pub const CRANK_CAPACITY: i64 = WHEEL_CAPACITY / 2;

/// The stress capacity `kind` contributes as a rotation source (0 for every
/// kind that is not a source).
#[must_use]
pub const fn source_capacity(kind: Kind) -> i64 {
    match kind {
        Kind::Motor => MOTOR_CAPACITY,
        Kind::WaterWheel => WHEEL_CAPACITY,
        Kind::LargeWaterWheel => LARGE_WHEEL_CAPACITY,
        Kind::HandCrank => CRANK_CAPACITY,
        _ => 0,
    }
}

/// Solves every node's speed in RPM (0 when no motor reaches it), in input
/// order. Straight propagation along a shared axis keeps the speed; a cogwheel
/// meshing beside another cogwheel reverses it. A node reached twice keeps the
/// first assignment (slice-1 simplification: no conflict status).
#[must_use]
pub fn solve(nodes: &[Node]) -> Vec<i64> {
    solve_assigned(nodes).0
}

/// [`solve`] plus which nodes a source reached. The stress capacity probe
/// needs reachability, not only the resulting speed: a chain of halvings can
/// legitimately produce 0 without the node being disconnected.
fn solve_assigned(nodes: &[Node]) -> (Vec<i64>, Vec<bool>) {
    use std::collections::{HashMap, VecDeque};

    let mut speeds = vec![0_i64; nodes.len()];
    let mut assigned = vec![false; nodes.len()];
    let by_pos: HashMap<[i32; 3], usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.pos, i))
        .collect();

    let mut queue: VecDeque<usize> = VecDeque::new();
    for (i, node) in nodes.iter().enumerate() {
        let seed = match node.kind {
            Kind::Motor => Some(MOTOR_RPM),
            Kind::WaterWheel => Some(WHEEL_RPM),
            Kind::LargeWaterWheel => Some(LARGE_WHEEL_RPM),
            Kind::HandCrank => Some(CRANK_RPM),
            _ => None,
        };
        if let Some(rpm) = seed {
            speeds[i] = rpm;
            assigned[i] = true;
            queue.push_back(i);
        }
    }

    while let Some(i) = queue.pop_front() {
        let from = nodes[i];
        let speed = speeds[i];

        // Straight drive: a neighbour one step along the shared axis, both
        // parts aligned with that step, turns at the same speed — through a
        // plain shaft, cogwheel, unpowered clutch, or unpowered gearshift.
        // A powered clutch breaks this drive entirely (downstream keeps
        // whatever another path gives it); a powered gearshift reverses it.
        // A gearbox relays on every face instead (handled below), and
        // accepts entry on any face regardless of its own axis.
        let straight_speed = match from.kind {
            Kind::ClutchPowered
            | Kind::Gearbox
            | Kind::Belt
            | Kind::ChainDrive
            | Kind::ChainGearshift
            | Kind::ChainGearshiftPowered
            | Kind::Gauge
            | Kind::Millstone
            | Kind::Fan => None,
            Kind::GearshiftPowered | Kind::SequencedReverse => Some(-speed),
            Kind::SequencedFastForward => Some(speed * 2),
            Kind::SequencedFastReverse => Some(-speed * 2),
            _ => Some(speed),
        };
        if let Some(out) = straight_speed {
            for sign in [1_i32, -1] {
                let step = from.axis.step();
                let dir = [step[0] * sign, step[1] * sign, step[2] * sign];
                let at = add(from.pos, dir);
                if let Some(&j) = by_pos.get(&at) {
                    let to = nodes[j];
                    let aligned = to.axis.contains(dir) || to.kind == Kind::Gearbox;
                    if aligned && !assigned[j] {
                        speeds[j] = out;
                        assigned[j] = true;
                        queue.push_back(j);
                    }
                }
            }
        }

        // Gearbox relay: every face drives a shaft set into it, reversed —
        // straight through and around corners alike (jar ponder text).
        if from.kind == Kind::Gearbox {
            for dir in [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ] {
                let at = add(from.pos, dir);
                if let Some(&j) = by_pos.get(&at) {
                    let to = nodes[j];
                    if to.axis.contains(dir) && !assigned[j] {
                        speeds[j] = -speed;
                        assigned[j] = true;
                        queue.push_back(j);
                    }
                }
            }
        }

        // Belt entry: a shaft (or cog, clutch side, gearshift side) beside a
        // belt segment feeds it at identical speed — through a powered
        // gearshift the feed reverses, through a powered clutch it stops.
        // The belt's run axis says which perpendicular step is its side.
        if from.kind != Kind::Belt
            && let Some(out) = straight_speed
        {
            for perp in from.axis.perpendicular() {
                for sign in [1_i32, -1] {
                    let step = perp.step();
                    let dir = [step[0] * sign, step[1] * sign, step[2] * sign];
                    let at = add(from.pos, dir);
                    if let Some(&j) = by_pos.get(&at) {
                        let to = nodes[j];
                        let chain_entry = matches!(
                            to.kind,
                            Kind::Belt
                                | Kind::ChainDrive
                                | Kind::ChainGearshift
                                | Kind::ChainGearshiftPowered
                        ) && to.axis == perp;
                        if chain_entry && !assigned[j] {
                            speeds[j] = out;
                            assigned[j] = true;
                            queue.push_back(j);
                        }
                    }
                }
            }
        }

        // Belt/chain drive: along the run, a belt or chain segment carries
        // speed to the next segment and out into whatever shaft sits at its
        // end (the parallel shaft, offset from the entry shaft, or a
        // through-shaft). A powered chain gearshift doubles what it
        // transmits onward (jar ponder text_2); everything else passes 1:1.
        if matches!(
            from.kind,
            Kind::Belt | Kind::ChainDrive | Kind::ChainGearshift | Kind::ChainGearshiftPowered
        ) {
            let out = if from.kind == Kind::ChainGearshiftPowered {
                speed * 2
            } else {
                speed
            };
            for sign in [1_i32, -1] {
                let step = from.axis.step();
                let dir = [step[0] * sign, step[1] * sign, step[2] * sign];
                let at = add(from.pos, dir);
                if let Some(&j) = by_pos.get(&at)
                    && !assigned[j]
                {
                    speeds[j] = out;
                    assigned[j] = true;
                    queue.push_back(j);
                }
            }
        }

        // Mesh drive: a cogwheel beside this cogwheel, one step along a
        // perpendicular axis and turning on the same axis, reverses. Size
        // changes the magnitude: plain -> large halves, large -> plain
        // doubles, same-size pairs keep it (slice-5 ratio transform).
        if matches!(
            from.kind,
            Kind::Cogwheel
                | Kind::LargeCogwheel
                | Kind::EncasedLargeCogwheel
                | Kind::BrassEncasedLargeCogwheel
                | Kind::EncasedCogwheel
                | Kind::BrassEncasedCogwheel
        ) {
            for perp in from.axis.perpendicular() {
                for sign in [1_i32, -1] {
                    let step = perp.step();
                    let dir = [step[0] * sign, step[1] * sign, step[2] * sign];
                    let at = add(from.pos, dir);
                    if let Some(&j) = by_pos.get(&at) {
                        let to = nodes[j];
                        let meshing = matches!(
                            to.kind,
                            Kind::Cogwheel
                                | Kind::LargeCogwheel
                                | Kind::EncasedLargeCogwheel
                                | Kind::BrassEncasedLargeCogwheel
                                | Kind::EncasedCogwheel
                                | Kind::BrassEncasedCogwheel
                                | Kind::Millstone
                        );
                        if meshing && to.axis == from.axis && !assigned[j] {
                            let scaled = match (is_large_cog(from.kind), is_large_cog(to.kind)) {
                                (false, true) => speed / 2,
                                (true, false) => speed * 2,
                                _ => speed,
                            };
                            speeds[j] = -scaled;
                            assigned[j] = true;
                            queue.push_back(j);
                        }
                    }
                }
            }
        }

        // Right-angle mesh (slice 6): two large cogwheels whose axes are
        // perpendicular connect at right angles (jar ponder text). Contact
        // geometry in this 1-block model: the partner sits one step along
        // the axes' shared perpendicular (perpendicular to both axes).
        // Same size -> ratio 1, mesh sign reversed. Plain cogs at right
        // angles never connect (covered by the equal-axis requirement above).
        if from.kind == Kind::LargeCogwheel {
            for perp in from.axis.perpendicular() {
                for sign in [1_i32, -1] {
                    let step = perp.step();
                    let dir = [step[0] * sign, step[1] * sign, step[2] * sign];
                    let at = add(from.pos, dir);
                    if let Some(&j) = by_pos.get(&at) {
                        let to = nodes[j];
                        let right_angle = to.kind == Kind::LargeCogwheel
                            && to.axis != from.axis
                            && !to.axis.contains(dir);
                        if right_angle && !assigned[j] {
                            speeds[j] = -speed;
                            assigned[j] = true;
                            queue.push_back(j);
                        }
                    }
                }
            }
        }
    }

    (speeds, assigned)
}

/// The stress capacity of the kinetic network `start` belongs to: the sum of
/// the capacities of every source that can actually drive `start` through the
/// solver's own connection rules. Exact per rule because each probe runs the
/// real solver with one source left active: a source in a different
/// sub-network (a perpendicular shaft touching a cog, or past an open clutch)
/// is not counted. Stress *impact* is not modelled (no landed consumer takes
/// stress), so this is the network's full capacity.
#[must_use]
pub fn network_capacity(nodes: &[Node], start: usize) -> i64 {
    let mut total = 0;
    for (i, node) in nodes.iter().enumerate() {
        let capacity = source_capacity(node.kind);
        if capacity == 0 {
            continue;
        }
        let mut probe = nodes.to_vec();
        for (j, other) in probe.iter_mut().enumerate() {
            if j != i {
                other.kind = inert(other.kind);
            }
        }
        let (_, assigned) = solve_assigned(&probe);
        if assigned.get(start).copied().unwrap_or(false) {
            total += capacity;
        }
    }
    total
}

/// The pass-through twin of a source, so a capacity probe keeps the network's
/// shape but only one source: a motor becomes a plain shaft and a wheel its
/// still form (both carry rotation driven into them exactly like the source).
const fn inert(kind: Kind) -> Kind {
    match kind {
        Kind::Motor => Kind::Shaft,
        Kind::WaterWheel => Kind::WaterWheelStill,
        Kind::LargeWaterWheel => Kind::LargeWaterWheelStill,
        Kind::HandCrank => Kind::HandCrankIdle,
        other => other,
    }
}

/// Whether a cog kind counts as the large size class for mesh ratios
/// (plain large cogwheels and both encased large variants).
#[must_use]
pub const fn is_large_cog(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::LargeCogwheel | Kind::EncasedLargeCogwheel | Kind::BrassEncasedLargeCogwheel
    )
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The block-state speed class for a solved RPM, named so the state string
/// reads `speed=fwd`/`speed=rev` in game. Sign-based since slice 5: mesh
/// ratios produce half/double magnitudes (±16/±64) that still read as
/// driven in their direction; only exactly 0 reads `stop`.
#[must_use]
pub const fn speed_class(rpm: i64) -> &'static str {
    if rpm > 0 {
        "fwd"
    } else if rpm < 0 {
        "rev"
    } else {
        "stop"
    }
}

/// One carried milling recipe: the input item id, its guaranteed outputs
/// (item id and count; upstream chance bonus outputs are not modelled), and
/// the processing time in ticks at the base speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MillingRecipe {
    pub input: &'static str,
    pub outputs: &'static [(&'static str, u32)],
    pub time: u32,
}

/// The carried milling table, derived from the jar's
/// `data/create/recipe/milling/`: concrete item inputs only, every input and
/// output present in the 26.3 item registry, guaranteed outputs only. The
/// derivation is recorded in `ports/_shared/evidence/create_reborn/
/// gate-machines.log`; tags are skipped like every other tag in this port.
mod milling;
pub use milling::MILLING;

/// The milling recipe for an input item id, if one is carried.
#[must_use]
pub fn milling_for(input: &str) -> Option<&'static MillingRecipe> {
    MILLING.iter().find(|recipe| recipe.input == input)
}

/// The millstone's output slots: the most distinct guaranteed results one
/// carried recipe has.
pub const MILLSTONE_OUTPUT_SLOTS: usize = 3;

/// The millstone's saved plain-data state: progress in ticks, the input stack
/// (item id, count) and its output stacks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MillstoneState {
    pub progress: i64,
    pub input: Option<(String, u32)>,
    pub outputs: [Option<(String, u32)>; MILLSTONE_OUTPUT_SLOTS],
}

/// One millstone tick: while `rotating`, an input with a carried recipe and
/// room for its guaranteed outputs advances the progress; at the recipe's
/// time one input item is consumed and its outputs are added. Returns
/// whether the saved state changed. The rate is the speed class only, a
/// recorded deviation: the class is what the block state carries.
pub fn tick_millstone(state: &mut MillstoneState, rotating: bool) -> bool {
    if !rotating {
        return false;
    }
    let Some((input_id, input_count)) = state.input.clone() else {
        return false;
    };
    let Some(recipe) = milling_for(&input_id) else {
        return false;
    };
    if !can_accept(&state.outputs, recipe.outputs) {
        return false;
    }
    state.progress += 1;
    if state.progress < i64::from(recipe.time) {
        return true;
    }
    state.progress = 0;
    state.input = if input_count > 1 {
        Some((input_id, input_count - 1))
    } else {
        None
    };
    add_outputs(&mut state.outputs, recipe.outputs);
    true
}

/// Whether every result fits the output slots (same-id merge with room, then
/// empty slots).
fn can_accept(
    outputs: &[Option<(String, u32)>; MILLSTONE_OUTPUT_SLOTS],
    results: &[(&str, u32)],
) -> bool {
    let mut probe: [Option<(String, u32)>; MILLSTONE_OUTPUT_SLOTS] = Default::default();
    probe.clone_from(outputs);
    results
        .iter()
        .all(|(id, count)| add_one(&mut probe, id, *count))
}

/// Adds every result to the output slots, as [`can_accept`] proved they fit.
fn add_outputs(
    outputs: &mut [Option<(String, u32)>; MILLSTONE_OUTPUT_SLOTS],
    results: &[(&str, u32)],
) {
    for (id, count) in results {
        add_one(outputs, id, *count);
    }
}

/// One result into the first same-id slot with room, else the first empty
/// slot. A slot holds one stack (64).
fn add_one(
    slots: &mut [Option<(String, u32)>; MILLSTONE_OUTPUT_SLOTS],
    id: &str,
    count: u32,
) -> bool {
    for slot in slots.iter_mut() {
        if let Some((slot_id, slot_count)) = slot
            && slot_id == id
            && *slot_count + count <= 64
        {
            *slot_count += count;
            return true;
        }
    }
    for slot in slots.iter_mut() {
        if slot.is_none() {
            *slot = Some((id.to_owned(), count));
            return true;
        }
    }
    false
}

/// The four air types a fan catalyst selects: the processing the jar's
/// catalyst tags and its ponder scene name (water washes, fire smokes, lava
/// blasts, soul fire haunts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FanProcessing {
    Washing,
    Smoking,
    Blasting,
    Haunting,
}

/// One carried fan-processing recipe: the air type, the input item id, its
/// guaranteed outputs (item id and count) and the processing time in ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FanRecipe {
    pub processing: FanProcessing,
    pub input: &'static str,
    pub outputs: &'static [(&'static str, u32)],
    pub time: u32,
}

/// The carried fan-processing table, derived from the jar's
/// `data/create/recipe/{splashing,smoking,blasting,haunting}/`: concrete item
/// inputs only, every input and output present in the 26.3 item registry,
/// guaranteed outputs only. Generated by `tools/gen_fan.py`.
mod fan;
pub use fan::FAN;

/// The fan recipe for an air type and an input item id, if one is carried.
#[must_use]
pub fn fan_for(processing: FanProcessing, input: &str) -> Option<&'static FanRecipe> {
    FAN.iter()
        .find(|recipe| recipe.processing == processing && recipe.input == input)
}

/// The air type a catalyst block state selects, if it is one of the jar's
/// catalysts: water (any level) washes, lava blasts, fire or a lit campfire
/// smokes, lit soul fire or soul campfire haunts. The jar's blaze-burner
/// entries are not ported (no blaze burner in this port) and a waterlogged
/// block is not read (no carried waterlogged catalyst); both recorded.
#[must_use]
pub fn fan_processing_for_catalyst(state: &str) -> Option<FanProcessing> {
    let (name, props) = state.split_once('[').unwrap_or((state, ""));
    let props = props.strip_suffix(']').unwrap_or(props);
    let lit = !props.split(',').any(|pair| pair == "lit=false");
    match name {
        "minecraft:water" => Some(FanProcessing::Washing),
        "minecraft:lava" => Some(FanProcessing::Blasting),
        "minecraft:fire" => Some(FanProcessing::Smoking),
        "minecraft:campfire" if lit => Some(FanProcessing::Smoking),
        "minecraft:soul_fire" => Some(FanProcessing::Haunting),
        "minecraft:soul_campfire" if lit => Some(FanProcessing::Haunting),
        _ => None,
    }
}

/// The first catalyst along an airflow path (nearest cell first) and its
/// distance in blocks (1 for the cell right in front of the fan). The scan
/// stops at the first block the air cannot pass: only air is passable
/// (non-solid decorations are a recorded simplification).
#[must_use]
pub fn first_catalyst(path: &[&str]) -> Option<(FanProcessing, usize)> {
    for (index, state) in path.iter().enumerate() {
        if let Some(kind) = fan_processing_for_catalyst(state) {
            return Some((kind, index + 1));
        }
        if !airflow_passes(state) {
            return None;
        }
    }
    None
}

/// Whether the air current passes through a block state: only air does.
fn airflow_passes(state: &str) -> bool {
    let (name, _) = state.split_once('[').unwrap_or((state, ""));
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

/// How many blocks a fan's airflow reaches. Port constant: upstream's range
/// depends on the fan's speed (3 to 20 blocks); this port's solver carries
/// the speed class only, so one range serves every rotation (recorded
/// deviation). Ten blocks leave a carried item room to stay in the stream for
/// its recipe time at the terminal speed below.
pub const FAN_RANGE: i32 = 10;

/// The velocity a fan adds to an entity per tick, along its airflow. Port
/// constant, like the source speeds.
pub const FAN_PUSH: f64 = 0.05;

/// The speed at which a fan's air stops accelerating an entity: the stream's
/// terminal speed. Port constant: without it the per-tick impulse compounds
/// without bound and items shoot through the airflow's walls instead of being
/// carried. One block per second keeps an item in the stream for the five
/// seconds a recipe takes.
pub const FAN_TERMINAL: f64 = 0.05;

/// The push a fan applies to an entity moving at `along` (its velocity on the
/// airflow direction): the per-tick impulse until the terminal speed is
/// reached, then none. A negative `along` (moving against the stream) pushes.
#[must_use]
pub fn fan_push(along: f64) -> Option<f64> {
    (along < FAN_TERMINAL).then_some(FAN_PUSH)
}

/// Whether an item at airflow cell `index` (1 = the cell in front of the
/// fan) is in the processed window: downstream of the catalyst when the fan
/// blows outward, upstream of it when the fan draws air in.
#[must_use]
pub fn in_airflow_window(index: i32, catalyst: usize, blowing: bool) -> bool {
    let catalyst = i32::try_from(catalyst).unwrap_or(i32::MAX);
    if blowing {
        index >= catalyst
    } else {
        index <= catalyst
    }
}

/// The fan's saved processing state: progress on the current target and the
/// target item entity's uuid text (a changed target restarts the progress).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FanState {
    pub progress: i64,
    pub target: Option<String>,
}

/// What one fan tick did: nothing, advanced the progress, or finished the
/// recipe (the glue then consumes the input and emits the outputs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FanTick {
    Idle,
    Advanced,
    Processed(&'static FanRecipe),
}

/// One fan processing tick: `processing` is the catalyst's air type (None
/// when the airflow passes no catalyst) and `target` is the nearest item in
/// the processed window as (entity uuid text, item id). A missing catalyst or
/// target, or a target without a carried recipe, advances nothing but keeps
/// the progress of the item it was tracking (a bounce must not undo it); a
/// new target starts from zero; at the recipe's time the tick reports it.
pub fn tick_fan(
    state: &mut FanState,
    processing: Option<FanProcessing>,
    target: Option<(&str, &str)>,
) -> FanTick {
    let current = match (processing, target) {
        (Some(processing), Some((uuid, item))) => {
            fan_for(processing, item).map(|recipe| (uuid, recipe))
        }
        _ => None,
    };
    let Some((uuid, recipe)) = current else {
        return FanTick::Idle;
    };
    if state.target.as_deref() != Some(uuid) {
        state.target = Some(uuid.to_owned());
        state.progress = 0;
    }
    state.progress += 1;
    if state.progress >= i64::from(recipe.time) {
        state.progress = 0;
        return FanTick::Processed(recipe);
    }
    FanTick::Advanced
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shaft(x: i32, axis: Axis) -> Node {
        Node {
            pos: [x, 100, 0],
            kind: Kind::Shaft,
            axis,
        }
    }

    fn cog(x: i32, y: i32, axis: Axis) -> Node {
        Node {
            pos: [x, y, 0],
            kind: Kind::Cogwheel,
            axis,
        }
    }

    fn motor(axis: Axis) -> Node {
        Node {
            pos: [0, 100, 0],
            kind: Kind::Motor,
            axis,
        }
    }

    #[test]
    fn straight_shaft_line_carries_motor_speed_to_the_end() {
        let nodes = [motor(Axis::X), shaft(1, Axis::X), shaft(2, Axis::X)];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn disconnected_shaft_stays_stopped() {
        let nodes = [motor(Axis::X), shaft(9, Axis::X)];
        assert_eq!(solve(&nodes), [MOTOR_RPM, 0]);
    }

    #[test]
    fn meshed_cogwheel_reverses_speed() {
        // Motor and first cog share the x axis coaxially; the second cog sits
        // beside the first (along z), teeth meshed, so it turns the other way.
        let nodes = [
            motor(Axis::X),
            cog(1, 100, Axis::X),
            Node {
                pos: [1, 100, 1],
                kind: Kind::Cogwheel,
                axis: Axis::X,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM]);
    }

    #[test]
    fn a_second_mesh_reverses_back() {
        let nodes = [
            motor(Axis::X),
            cog(1, 100, Axis::X),
            Node {
                pos: [1, 100, 1],
                kind: Kind::Cogwheel,
                axis: Axis::X,
            },
            Node {
                pos: [1, 100, 2],
                kind: Kind::Cogwheel,
                axis: Axis::X,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn axis_mismatch_does_not_connect() {
        // A z-axis shaft beside an x-axis shaft along x: the faces never meet.
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::Shaft,
                axis: Axis::Z,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, 0]);
    }

    #[test]
    fn motor_drives_both_coaxial_sides() {
        let nodes = [
            Node {
                pos: [-1, 100, 0],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
            motor(Axis::X),
            shaft(1, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn shaft_beside_cogwheel_sideways_does_not_mesh() {
        // Only cog-to-cog contact meshes; a shaft alongside a cog is inert.
        let nodes = [
            motor(Axis::X),
            cog(1, 100, Axis::X),
            Node {
                pos: [1, 100, 1],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(solve(&nodes)[2], 0);
    }

    fn inline(x: i32, kind: Kind) -> Node {
        Node {
            pos: [x, 100, 0],
            kind,
            axis: Axis::X,
        }
    }

    #[test]
    fn unpowered_clutch_passes_rotation_straight() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            inline(2, Kind::Clutch),
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn powered_clutch_breaks_the_connection_downstream() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            inline(2, Kind::ClutchPowered),
            shaft(3, Axis::X),
            shaft(4, Axis::X),
        ];
        // Upstream of the clutch still turns; downstream of it does not.
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0, 0]);
    }

    #[test]
    fn unpowered_gearshift_passes_rotation_straight() {
        let nodes = [
            motor(Axis::X),
            inline(1, Kind::Gearshift),
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn powered_gearshift_reverses_downstream() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            inline(2, Kind::GearshiftPowered),
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM]);
    }

    #[test]
    fn gearbox_reverses_a_straight_connection() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            inline(2, Kind::Gearbox),
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM]);
    }

    #[test]
    fn gearbox_relays_around_a_corner_mirrored() {
        // Input along x into the gearbox side face; output along z. The
        // gearbox's own axis is y: entry must not need axis alignment.
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::Gearbox,
                axis: Axis::Y,
            },
            Node {
                pos: [2, 100, 1],
                kind: Kind::Shaft,
                axis: Axis::Z,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM]);
    }

    #[test]
    fn powered_clutch_downstream_can_be_driven_by_another_path() {
        // A second motor past the open clutch still drives its own side.
        let nodes = [
            motor(Axis::X),
            inline(1, Kind::ClutchPowered),
            shaft(2, Axis::X),
            Node {
                pos: [3, 100, 0],
                kind: Kind::Motor,
                axis: Axis::X,
            },
        ];
        let speeds = solve(&nodes);
        assert_eq!(speeds[2], MOTOR_RPM);
    }

    fn belt(x: i32, z: i32, run: Axis) -> Node {
        Node {
            pos: [x, 100, z],
            kind: Kind::Belt,
            axis: run,
        }
    }

    #[test]
    fn belt_drives_a_parallel_shaft_offset_by_two() {
        // Motor and pulley shaft A share the x axis; the belt runs along z
        // from A to the parallel shaft B, offset 2 from A. Identical speed.
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            belt(1, 1, Axis::Z),
            Node {
                pos: [1, 100, 2],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_missing_belt_segment_stops_the_far_shaft() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [1, 100, 2],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, 0]);
    }

    #[test]
    fn a_two_segment_belt_chain_carries_speed_through() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            belt(1, 1, Axis::Z),
            belt(1, 2, Axis::Z),
            Node {
                pos: [1, 100, 3],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(
            solve(&nodes),
            [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]
        );
    }

    #[test]
    fn the_far_side_drives_back_through_the_belt() {
        // Motor on the B side: belt and pulley A still receive identical speed.
        let nodes = [
            Node {
                pos: [1, 100, 0],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
            belt(1, 1, Axis::Z),
            Node {
                pos: [1, 100, 2],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
            Node {
                pos: [2, 100, 2],
                kind: Kind::Motor,
                axis: Axis::X,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    fn wheel(x: i32, kind: Kind) -> Node {
        Node {
            pos: [x, 100, 0],
            kind,
            axis: Axis::X,
        }
    }

    #[test]
    fn a_flowing_water_wheel_seeds_the_network() {
        let nodes = [
            wheel(0, Kind::WaterWheel),
            shaft(1, Axis::X),
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [WHEEL_RPM, WHEEL_RPM, WHEEL_RPM]);
    }

    #[test]
    fn a_still_water_wheel_does_not_drive() {
        let nodes = [wheel(0, Kind::WaterWheelStill), shaft(1, Axis::X)];
        assert_eq!(solve(&nodes), [0, 0]);
    }

    #[test]
    fn a_still_wheel_passes_motor_rotation_through() {
        let nodes = [
            motor(Axis::X),
            wheel(1, Kind::WaterWheelStill),
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_flowing_large_water_wheel_seeds_at_half_the_wheel_speed() {
        // Jar ponder text_3: large wheels "rotate only at half the speed of
        // regular water wheels".
        let nodes = [wheel(0, Kind::LargeWaterWheel), shaft(1, Axis::X)];
        assert_eq!(solve(&nodes), [LARGE_WHEEL_RPM, LARGE_WHEEL_RPM]);
    }

    #[test]
    fn a_still_large_water_wheel_does_not_drive() {
        let nodes = [wheel(0, Kind::LargeWaterWheelStill), shaft(1, Axis::X)];
        assert_eq!(solve(&nodes), [0, 0]);
    }

    #[test]
    fn a_still_large_wheel_passes_motor_rotation_through() {
        let nodes = [
            motor(Axis::X),
            wheel(1, Kind::LargeWaterWheelStill),
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_turned_hand_crank_seeds_the_network() {
        let nodes = [
            wheel(0, Kind::HandCrank),
            shaft(1, Axis::X),
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [CRANK_RPM, CRANK_RPM, CRANK_RPM]);
    }

    #[test]
    fn an_idle_hand_crank_does_not_drive() {
        let nodes = [wheel(0, Kind::HandCrankIdle), shaft(1, Axis::X)];
        assert_eq!(solve(&nodes), [0, 0]);
    }

    #[test]
    fn an_idle_crank_passes_motor_rotation_through() {
        let nodes = [
            motor(Axis::X),
            wheel(1, Kind::HandCrankIdle),
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_turned_crank_contributes_its_capacity_to_a_gauge() {
        let nodes = [
            wheel(0, Kind::HandCrank),
            shaft(1, Axis::X),
            gauge(2, Axis::X),
        ];
        assert_eq!(network_capacity(&nodes, 2), CRANK_CAPACITY);
        // An idle crank is no source, so it contributes nothing.
        let idle = [
            wheel(0, Kind::HandCrankIdle),
            shaft(1, Axis::X),
            gauge(2, Axis::X),
        ];
        assert_eq!(network_capacity(&idle, 2), 0);
    }

    fn large_cog(x: i32, y: i32, z: i32, axis: Axis) -> Node {
        Node {
            pos: [x, y, z],
            kind: Kind::LargeCogwheel,
            axis,
        }
    }

    #[test]
    fn a_plain_cog_meshing_a_large_cog_halves_and_reverses() {
        // Motor -> shaft -> plain cog (+32); large cog meshed beside it at
        // half speed reversed; far shaft coaxial with the large cog reads -16.
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            cog(2, 100, Axis::X),
            large_cog(2, 100, 1, Axis::X),
            Node {
                pos: [3, 100, 1],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(
            solve(&nodes),
            [
                MOTOR_RPM,
                MOTOR_RPM,
                MOTOR_RPM,
                -MOTOR_RPM / 2,
                -MOTOR_RPM / 2
            ]
        );
    }

    #[test]
    fn a_large_cog_driving_a_plain_cog_doubles_and_reverses() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            large_cog(2, 100, 0, Axis::X),
            Node {
                pos: [2, 100, 1],
                kind: Kind::Cogwheel,
                axis: Axis::X,
            },
            Node {
                pos: [3, 100, 1],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(
            solve(&nodes),
            [
                MOTOR_RPM,
                MOTOR_RPM,
                MOTOR_RPM,
                -MOTOR_RPM * 2,
                -MOTOR_RPM * 2
            ]
        );
    }

    #[test]
    fn two_large_cogs_mesh_at_equal_speed_reversed() {
        let nodes = [
            motor(Axis::X),
            large_cog(1, 100, 0, Axis::X),
            large_cog(1, 100, 1, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM]);
    }

    #[test]
    fn speed_class_reads_half_and_double_speeds_by_sign() {
        assert_eq!(speed_class(MOTOR_RPM / 2), "fwd");
        assert_eq!(speed_class(-MOTOR_RPM / 2), "rev");
        assert_eq!(speed_class(MOTOR_RPM * 2), "fwd");
        assert_eq!(speed_class(-MOTOR_RPM * 2), "rev");
    }

    #[test]
    fn a_right_angle_large_pair_transfers_reversed_at_equal_speed() {
        // Gate-derived geometry: second large cog one step along the shared
        // perpendicular (Y for an X/Z pair), axis Z. Same size -> ratio 1,
        // mesh sign reversed -> far Z shaft reads -32.
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            large_cog(2, 100, 0, Axis::X),
            large_cog(2, 101, 0, Axis::Z),
            Node {
                pos: [2, 101, 1],
                kind: Kind::Shaft,
                axis: Axis::Z,
            },
        ];
        assert_eq!(
            solve(&nodes),
            [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM, -MOTOR_RPM]
        );
    }

    #[test]
    fn a_plain_cog_right_angle_pair_does_not_connect() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            cog(2, 100, Axis::X),
            Node {
                pos: [2, 101, 0],
                kind: Kind::Cogwheel,
                axis: Axis::Z,
            },
            Node {
                pos: [2, 101, 1],
                kind: Kind::Shaft,
                axis: Axis::Z,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0, 0]);
    }

    #[test]
    fn an_encased_shaft_carries_speed_like_a_plain_shaft() {
        let nodes = [
            motor(Axis::X),
            Node {
                pos: [1, 100, 0],
                kind: Kind::EncasedShaft,
                axis: Axis::X,
            },
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_brass_encased_shaft_carries_speed_like_a_plain_shaft() {
        let nodes = [
            motor(Axis::X),
            Node {
                pos: [1, 100, 0],
                kind: Kind::BrassEncasedShaft,
                axis: Axis::X,
            },
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_metal_girder_encased_shaft_carries_speed_like_a_plain_shaft() {
        let nodes = [
            motor(Axis::X),
            Node {
                pos: [1, 100, 0],
                kind: Kind::MetalGirderEncasedShaft,
                axis: Axis::X,
            },
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_plain_cog_meshing_an_encased_large_cog_halves_and_reverses() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            cog(2, 100, Axis::X),
            Node {
                pos: [2, 100, 1],
                kind: Kind::EncasedLargeCogwheel,
                axis: Axis::X,
            },
            Node {
                pos: [3, 100, 1],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(
            solve(&nodes),
            [
                MOTOR_RPM,
                MOTOR_RPM,
                MOTOR_RPM,
                -MOTOR_RPM / 2,
                -MOTOR_RPM / 2
            ]
        );
    }

    #[test]
    fn a_brass_encased_large_cog_driving_a_plain_cog_doubles_and_reverses() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::BrassEncasedLargeCogwheel,
                axis: Axis::X,
            },
            Node {
                pos: [2, 100, 1],
                kind: Kind::Cogwheel,
                axis: Axis::X,
            },
            Node {
                pos: [3, 100, 1],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(
            solve(&nodes),
            [
                MOTOR_RPM,
                MOTOR_RPM,
                MOTOR_RPM,
                -MOTOR_RPM * 2,
                -MOTOR_RPM * 2
            ]
        );
    }

    #[test]
    fn an_encased_cog_meshing_a_plain_cog_reverses_at_full_speed() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            cog(2, 100, Axis::X),
            Node {
                pos: [2, 100, 1],
                kind: Kind::EncasedCogwheel,
                axis: Axis::X,
            },
            Node {
                pos: [3, 100, 1],
                kind: Kind::Shaft,
                axis: Axis::X,
            },
        ];
        assert_eq!(
            solve(&nodes),
            [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM, -MOTOR_RPM,]
        );
    }

    #[test]
    fn a_brass_encased_cog_carries_coaxial_speed_and_meshes_reversed() {
        let nodes = [
            motor(Axis::X),
            Node {
                pos: [1, 100, 0],
                kind: Kind::BrassEncasedCogwheel,
                axis: Axis::X,
            },
            Node {
                pos: [1, 100, 1],
                kind: Kind::Cogwheel,
                axis: Axis::X,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM]);
    }

    fn chain(x: i32, z: i32, kind: Kind) -> Node {
        Node {
            pos: [x, 100, z],
            kind,
            axis: Axis::Z,
        }
    }

    fn far_shaft(x: i32, z: i32) -> Node {
        Node {
            pos: [x, 100, z],
            kind: Kind::Shaft,
            axis: Axis::X,
        }
    }

    #[test]
    fn a_chain_drive_segment_passes_speed_to_the_parallel_shaft() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            chain(1, 1, Kind::ChainDrive),
            far_shaft(1, 2),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn an_unpowered_chain_gearshift_behaves_like_a_chain_drive() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            chain(1, 1, Kind::ChainGearshift),
            far_shaft(1, 2),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_powered_chain_gearshift_doubles_downstream_speed() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            chain(1, 1, Kind::ChainGearshiftPowered),
            far_shaft(1, 2),
        ];
        assert_eq!(
            solve(&nodes),
            [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM * 2]
        );
    }

    fn inline_seq(x: i32, kind: Kind) -> Node {
        Node {
            pos: [x, 100, 0],
            kind,
            axis: Axis::X,
        }
    }

    #[test]
    fn a_forward_sequenced_gearshift_passes_speed() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            inline_seq(2, Kind::SequencedForward),
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, MOTOR_RPM]);
    }

    #[test]
    fn a_reversed_sequenced_gearshift_flips_downstream() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            inline_seq(2, Kind::SequencedReverse),
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM]);
    }

    #[test]
    fn a_fast_sequenced_gearshift_doubles_downstream() {
        let nodes = [
            motor(Axis::X),
            inline_seq(1, Kind::SequencedFastForward),
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM * 2]);
        let nodes = [
            motor(Axis::X),
            inline_seq(1, Kind::SequencedFastReverse),
            shaft(2, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM * 2]);
    }

    #[test]
    fn speed_class_names_each_slice1_speed() {
        assert_eq!(speed_class(MOTOR_RPM), "fwd");
        assert_eq!(speed_class(0), "stop");
        assert_eq!(speed_class(-MOTOR_RPM), "rev");
    }

    fn gauge(x: i32, axis: Axis) -> Node {
        Node {
            pos: [x, 100, 0],
            kind: Kind::Gauge,
            axis,
        }
    }

    #[test]
    fn a_gauge_reads_a_driven_shaft_but_does_not_transmit() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            gauge(2, Axis::X),
            shaft(3, Axis::X),
        ];
        // The gauge reads the line's speed; the shaft past it stays stopped.
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }

    #[test]
    fn a_gauge_on_an_unpowered_network_reads_zero() {
        let nodes = [gauge(0, Axis::X)];
        assert_eq!(solve(&nodes), [0]);
        assert_eq!(network_capacity(&nodes, 0), 0);
    }

    #[test]
    fn motor_capacity_reaches_a_gauge_on_its_network() {
        let nodes = [motor(Axis::X), shaft(1, Axis::X), gauge(2, Axis::X)];
        assert_eq!(network_capacity(&nodes, 2), MOTOR_CAPACITY);
    }

    #[test]
    fn two_motors_in_one_network_add_their_capacities() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            gauge(2, Axis::X),
            Node {
                pos: [-1, 100, 0],
                kind: Kind::Motor,
                axis: Axis::X,
            },
        ];
        assert_eq!(network_capacity(&nodes, 2), MOTOR_CAPACITY * 2);
    }

    #[test]
    fn a_source_in_a_different_network_is_not_counted() {
        // The second motor sits one step above the line on Y with a Z axis:
        // adjacent, but the solver never joins it to the X-axis line.
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            gauge(2, Axis::X),
            Node {
                pos: [1, 101, 0],
                kind: Kind::Motor,
                axis: Axis::Z,
            },
        ];
        assert_eq!(network_capacity(&nodes, 2), MOTOR_CAPACITY);
    }

    #[test]
    fn a_powered_clutch_cuts_the_capacity_downstream() {
        let nodes = [
            motor(Axis::X),
            inline(1, Kind::ClutchPowered),
            gauge(2, Axis::X),
        ];
        assert_eq!(solve(&nodes)[2], 0);
        assert_eq!(network_capacity(&nodes, 2), 0);
    }

    #[test]
    fn an_unpowered_clutch_keeps_the_capacity() {
        let nodes = [motor(Axis::X), inline(1, Kind::Clutch), gauge(2, Axis::X)];
        assert_eq!(network_capacity(&nodes, 2), MOTOR_CAPACITY);
    }

    #[test]
    fn wheel_capacities_keep_the_large_above_the_small() {
        let small = [
            wheel(0, Kind::WaterWheel),
            shaft(1, Axis::X),
            gauge(2, Axis::X),
        ];
        assert_eq!(network_capacity(&small, 2), WHEEL_CAPACITY);
        let large = [
            wheel(0, Kind::LargeWaterWheel),
            shaft(1, Axis::X),
            gauge(2, Axis::X),
        ];
        assert_eq!(network_capacity(&large, 2), LARGE_WHEEL_CAPACITY);
        // The ponder ordering: large wheel substantially above small, motor
        // above both (the numbers themselves are port constants).
        const { assert!(LARGE_WHEEL_CAPACITY > WHEEL_CAPACITY) };
        const { assert!(MOTOR_CAPACITY > LARGE_WHEEL_CAPACITY) };
    }

    #[test]
    fn a_still_wheel_contributes_no_capacity() {
        let nodes = [
            wheel(0, Kind::WaterWheelStill),
            shaft(1, Axis::X),
            gauge(2, Axis::X),
        ];
        assert_eq!(network_capacity(&nodes, 2), 0);
    }

    // -- slice 20: the millstone, the first machine -------------------------

    #[test]
    fn a_millstone_meshes_with_a_cogwheel_and_drives_nothing() {
        // motor (axis y) -> shaft -> cogwheel (axis y); the millstone sits
        // beside the cog and meshes (ponder text_2: powered from the side).
        let nodes = [
            Node {
                pos: [0, 102, 0],
                kind: Kind::Motor,
                axis: Axis::Y,
            },
            Node {
                pos: [0, 101, 0],
                kind: Kind::Shaft,
                axis: Axis::Y,
            },
            Node {
                pos: [0, 100, 0],
                kind: Kind::Cogwheel,
                axis: Axis::Y,
            },
            Node {
                pos: [1, 100, 0],
                kind: Kind::Millstone,
                axis: Axis::Y,
            },
            // A shaft coaxially past the millstone: a terminal drives nothing.
            Node {
                pos: [2, 100, 0],
                kind: Kind::Shaft,
                axis: Axis::Y,
            },
        ];
        assert_eq!(
            solve(&nodes),
            [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, -MOTOR_RPM, 0]
        );
    }

    #[test]
    fn the_milling_table_carries_concrete_vanilla_recipes() {
        let sugar = milling_for("minecraft:sugar_cane").expect("sugar cane is carried");
        assert_eq!(sugar.outputs, &[("minecraft:sugar", 2)]);
        assert_eq!(sugar.time, 50);
        let gravel = milling_for("minecraft:gravel").expect("gravel is carried");
        assert_eq!(gravel.outputs, &[("minecraft:flint", 1)]);
        assert_eq!(gravel.time, 250);
    }

    #[test]
    fn the_milling_table_carries_no_unknown_input() {
        assert_eq!(milling_for("minecraft:stone"), None);
        assert_eq!(milling_for("create_reborn:andesite_alloy"), None);
    }

    #[test]
    fn the_milling_table_is_sorted_unique_and_fits_the_outputs() {
        assert!(!MILLING.is_empty(), "the milling table is carried");
        for pair in MILLING.windows(2) {
            assert!(
                pair[0].input < pair[1].input,
                "{} should sort before {}",
                pair[0].input,
                pair[1].input
            );
        }
        for recipe in MILLING {
            assert!(!recipe.outputs.is_empty(), "{} has no output", recipe.input);
            assert!(
                recipe.outputs.len() <= MILLSTONE_OUTPUT_SLOTS,
                "{} has more distinct outputs than the millstone has slots",
                recipe.input
            );
            assert!(recipe.time > 0, "{} takes no time", recipe.input);
        }
    }

    fn millstone(input: Option<(&str, u32)>) -> MillstoneState {
        MillstoneState {
            input: input.map(|(id, count)| (id.to_owned(), count)),
            ..MillstoneState::default()
        }
    }

    #[test]
    fn a_millstone_grinds_after_the_recipe_time() {
        let mut state = millstone(Some(("minecraft:sugar_cane", 2)));
        for tick in 1..=49 {
            assert!(tick_millstone(&mut state, true), "tick {tick} advanced");
        }
        assert_eq!(state.progress, 49);
        assert_eq!(state.input, Some(("minecraft:sugar_cane".into(), 2)));
        assert_eq!(state.outputs, [None, None, None]);
        assert!(tick_millstone(&mut state, true));
        assert_eq!(state.progress, 0, "a finished cycle restarts");
        assert_eq!(state.input, Some(("minecraft:sugar_cane".into(), 1)));
        assert_eq!(state.outputs[0], Some(("minecraft:sugar".into(), 2)));
    }

    #[test]
    fn a_stopped_millstone_does_not_grind() {
        let mut state = millstone(Some(("minecraft:sugar_cane", 2)));
        for _ in 0..60 {
            assert!(!tick_millstone(&mut state, false));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.outputs, [None, None, None]);
    }

    #[test]
    fn a_millstone_without_input_does_nothing() {
        let mut state = MillstoneState::default();
        assert!(!tick_millstone(&mut state, true));
        assert_eq!(state, MillstoneState::default());
    }

    #[test]
    fn an_input_without_a_recipe_does_not_grind() {
        let mut state = millstone(Some(("minecraft:stone", 1)));
        assert!(!tick_millstone(&mut state, true));
        assert_eq!(state.progress, 0);
    }

    #[test]
    fn a_second_batch_merges_into_the_output() {
        let mut state = MillstoneState {
            progress: 49,
            outputs: [Some(("minecraft:sugar".into(), 2)), None, None],
            ..millstone(Some(("minecraft:sugar_cane", 1)))
        };
        assert!(tick_millstone(&mut state, true));
        assert_eq!(state.outputs[0], Some(("minecraft:sugar".into(), 4)));
        assert_eq!(state.input, None, "the last input item was consumed");
    }

    #[test]
    fn a_full_output_holds_the_progress() {
        // Every output slot is full of a different item, so no result fits.
        let mut state = MillstoneState {
            outputs: [
                Some(("minecraft:sugar".into(), 64)),
                Some(("minecraft:bone_meal".into(), 64)),
                Some(("minecraft:flint".into(), 64)),
            ],
            ..millstone(Some(("minecraft:sugar_cane", 1)))
        };
        for _ in 0..60 {
            assert!(!tick_millstone(&mut state, true));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.input, Some(("minecraft:sugar_cane".into(), 1)));
    }

    #[test]
    fn a_multi_output_result_fills_each_slot() {
        // No carried recipe has more than one guaranteed result today; the
        // merge rule still holds several (a future recipe's results).
        let mut slots: [Option<(String, u32)>; MILLSTONE_OUTPUT_SLOTS] = [None, None, None];
        let results = [
            ("minecraft:magenta_dye", 1),
            ("minecraft:purple_dye", 1),
            ("minecraft:pink_dye", 1),
        ];
        assert!(can_accept(&slots, &results));
        add_outputs(&mut slots, &results);
        assert_eq!(slots[0], Some(("minecraft:magenta_dye".into(), 1)));
        assert_eq!(slots[1], Some(("minecraft:purple_dye".into(), 1)));
        assert_eq!(slots[2], Some(("minecraft:pink_dye".into(), 1)));
        // A fourth distinct result no longer fits.
        assert!(!can_accept(&slots, &[("minecraft:white_dye", 1)]));
        // A same-id result still merges.
        assert!(can_accept(&slots, &[("minecraft:pink_dye", 1)]));
    }

    #[test]
    fn the_allium_recipe_is_its_guaranteed_output() {
        // allium's file has several results; only the guaranteed one is carried.
        let allium = milling_for("minecraft:allium").expect("allium is carried");
        assert_eq!(allium.outputs, &[("minecraft:magenta_dye", 2)]);
        assert_eq!(allium.time, 50);
    }

    #[test]
    fn a_fan_reads_rotation_from_a_shaft_and_drives_nothing() {
        // motor (axis x) -> shaft -> fan; a shaft coaxially past the fan is
        // not driven: the fan is a terminal (it moves air, not rotation).
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::Fan,
                axis: Axis::X,
            },
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }

    #[test]
    fn a_fan_catalyst_selects_its_processing() {
        assert_eq!(
            fan_processing_for_catalyst("minecraft:water[level=0]"),
            Some(FanProcessing::Washing)
        );
        assert_eq!(
            fan_processing_for_catalyst("minecraft:water[level=5]"),
            Some(FanProcessing::Washing),
            "flowing water washes too"
        );
        assert_eq!(
            fan_processing_for_catalyst("minecraft:lava[level=0]"),
            Some(FanProcessing::Blasting)
        );
        assert_eq!(
            fan_processing_for_catalyst("minecraft:fire[age=0]"),
            Some(FanProcessing::Smoking)
        );
        assert_eq!(
            fan_processing_for_catalyst(
                "minecraft:campfire[facing=east,lit=true,signal_fire=false]"
            ),
            Some(FanProcessing::Smoking)
        );
        assert_eq!(
            fan_processing_for_catalyst("minecraft:soul_fire"),
            Some(FanProcessing::Haunting)
        );
        assert_eq!(
            fan_processing_for_catalyst("minecraft:soul_campfire[facing=north,lit=true]"),
            Some(FanProcessing::Haunting)
        );
        // An unlit campfire is no catalyst (public Create wiki), and plain
        // blocks or an empty read select nothing.
        assert_eq!(
            fan_processing_for_catalyst("minecraft:campfire[facing=east,lit=false]"),
            None
        );
        assert_eq!(fan_processing_for_catalyst("minecraft:stone"), None);
        assert_eq!(fan_processing_for_catalyst(""), None);
    }

    #[test]
    fn the_first_catalyst_along_the_path_wins() {
        let path = [
            "minecraft:air",
            "minecraft:water[level=0]",
            "minecraft:lava[level=0]",
        ];
        assert_eq!(first_catalyst(&path), Some((FanProcessing::Washing, 2)));
        let none = ["minecraft:stone", "minecraft:air"];
        assert_eq!(first_catalyst(&none), None);
    }

    #[test]
    fn a_fan_stops_pushing_at_the_terminal_speed() {
        assert_eq!(fan_push(0.0), Some(FAN_PUSH));
        // An item moving against the stream is still pushed.
        assert_eq!(fan_push(-0.5), Some(FAN_PUSH));
        assert_eq!(fan_push(FAN_TERMINAL), None);
        assert_eq!(fan_push(FAN_TERMINAL + 0.5), None);
    }

    #[test]
    fn a_solid_block_stops_the_airflow() {
        // The air current stops at the first block that is not air: a
        // catalyst behind a wall is never reached.
        let blocked = [
            "minecraft:air",
            "minecraft:stone",
            "minecraft:water[level=0]",
        ];
        assert_eq!(first_catalyst(&blocked), None);
        let open = ["minecraft:air", "minecraft:water[level=0]"];
        assert_eq!(first_catalyst(&open), Some((FanProcessing::Washing, 2)));
    }

    #[test]
    fn the_fan_table_carries_concrete_vanilla_recipes() {
        let wash =
            fan_for(FanProcessing::Washing, "minecraft:magma_block").expect("magma block washes");
        assert_eq!(wash.outputs, &[("minecraft:obsidian", 1)]);
        let haunt = fan_for(FanProcessing::Haunting, "minecraft:torch").expect("torch haunts");
        assert_eq!(haunt.outputs, &[("minecraft:soul_torch", 1)]);
        // The air type is part of the key: washing never answers a haunting.
        assert_eq!(fan_for(FanProcessing::Washing, "minecraft:torch"), None);
        assert_eq!(
            fan_for(FanProcessing::Haunting, "minecraft:magma_block"),
            None
        );
    }

    #[test]
    fn the_fan_table_is_sorted_unique_and_timed() {
        assert!(!FAN.is_empty(), "the fan table is carried");
        for pair in FAN.windows(2) {
            assert!(
                (pair[0].processing, pair[0].input) < (pair[1].processing, pair[1].input),
                "{} should sort before {}",
                pair[0].input,
                pair[1].input
            );
        }
        for recipe in FAN {
            assert!(!recipe.outputs.is_empty(), "{} has no output", recipe.input);
            assert!(recipe.time > 0, "{} takes no time", recipe.input);
            assert_eq!(fan_for(recipe.processing, recipe.input), Some(recipe));
        }
    }

    #[test]
    fn a_fan_processes_after_the_recipe_time() {
        let recipe =
            fan_for(FanProcessing::Washing, "minecraft:magma_block").expect("magma block washes");
        let mut state = FanState::default();
        for tick in 1..recipe.time {
            assert_eq!(
                tick_fan(
                    &mut state,
                    Some(FanProcessing::Washing),
                    Some(("uuid-1", "minecraft:magma_block"))
                ),
                FanTick::Advanced,
                "tick {tick} advanced"
            );
        }
        assert_eq!(state.progress, i64::from(recipe.time) - 1);
        match tick_fan(
            &mut state,
            Some(FanProcessing::Washing),
            Some(("uuid-1", "minecraft:magma_block")),
        ) {
            FanTick::Processed(done) => assert_eq!(done, recipe),
            other => panic!("expected the recipe to finish, got {other:?}"),
        }
        assert_eq!(state.progress, 0, "a finished cycle restarts");
    }

    #[test]
    fn a_second_item_does_not_inherit_the_first_progress() {
        let mut state = FanState::default();
        let target = Some(("uuid-1", "minecraft:magma_block"));
        assert_eq!(
            tick_fan(&mut state, Some(FanProcessing::Washing), target),
            FanTick::Advanced
        );
        assert_eq!(
            tick_fan(&mut state, Some(FanProcessing::Washing), target),
            FanTick::Advanced
        );
        assert_eq!(state.progress, 2);
        assert_eq!(
            tick_fan(
                &mut state,
                Some(FanProcessing::Washing),
                Some(("uuid-2", "minecraft:magma_block"))
            ),
            FanTick::Advanced
        );
        assert_eq!(state.progress, 1, "a new target starts from zero");
        assert_eq!(state.target.as_deref(), Some("uuid-2"));
    }

    #[test]
    fn progress_survives_a_momentary_absence() {
        // The item can bounce out of the airflow query for a tick: the
        // progress follows the item, not the fan's momentary blindness.
        let mut state = FanState::default();
        let target = Some(("uuid-1", "minecraft:magma_block"));
        assert_eq!(
            tick_fan(&mut state, Some(FanProcessing::Washing), target),
            FanTick::Advanced
        );
        assert_eq!(
            tick_fan(&mut state, Some(FanProcessing::Washing), None),
            FanTick::Idle
        );
        assert_eq!(state.progress, 1);
        assert_eq!(
            tick_fan(&mut state, Some(FanProcessing::Washing), target),
            FanTick::Advanced
        );
        assert_eq!(state.progress, 2);
    }

    #[test]
    fn no_catalyst_advances_nothing() {
        let mut state = FanState::default();
        assert_eq!(
            tick_fan(&mut state, None, Some(("uuid-1", "minecraft:magma_block"))),
            FanTick::Idle
        );
        assert_eq!(state.progress, 0);
        assert_eq!(state.target, None);
    }

    #[test]
    fn no_target_advances_nothing() {
        let mut state = FanState::default();
        assert_eq!(
            tick_fan(&mut state, Some(FanProcessing::Washing), None),
            FanTick::Idle
        );
        assert_eq!(state.progress, 0);
    }

    #[test]
    fn an_item_without_a_recipe_does_not_process() {
        let mut state = FanState::default();
        assert_eq!(
            tick_fan(
                &mut state,
                Some(FanProcessing::Washing),
                Some(("uuid-1", "minecraft:stone"))
            ),
            FanTick::Idle
        );
        assert_eq!(state.progress, 0);
    }

    #[test]
    fn the_airflow_window_sits_downstream_of_the_catalyst() {
        // Blowing outward: cells at or beyond the catalyst; drawing in:
        // cells between the fan and the catalyst.
        assert!(in_airflow_window(3, 2, true));
        assert!(in_airflow_window(2, 2, true));
        assert!(!in_airflow_window(1, 2, true));
        assert!(in_airflow_window(1, 2, false));
        assert!(!in_airflow_window(3, 2, false));
    }
}
