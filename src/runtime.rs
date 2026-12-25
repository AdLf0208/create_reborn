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
    /// A mechanical saw: a terminal driven coaxially from its back along its
    /// facing axis. It reads rotation and drives nothing onward; its block
    /// entity cuts items while it turns.
    Saw,
    /// A deployer: a terminal driven coaxially from its back along its facing
    /// axis. It reads rotation and drives nothing onward; its block entity
    /// applies the item in its hand to the block two cells ahead.
    Deployer,
    /// A mechanical press: a terminal driven coaxially from its back along
    /// its facing axis. It reads rotation and drives nothing onward; its
    /// block entity presses items while it turns.
    Press,
    /// A crushing wheel: a terminal driven coaxially along its axis. It
    /// reads rotation and drives nothing onward; its block entity crushes
    /// items while it turns.
    CrushingWheel,
    /// A basin: a terminal driven from its back along its facing axis. It
    /// reads rotation and drives nothing onward; its block entity mixes the
    /// items held in its container while it turns.
    Basin,
    /// A mechanical mixer: a terminal driven from above along its axis (the
    /// jar's mixer sits on a basin and its shaft is on its top face). It
    /// reads rotation and drives nothing onward; the basin directly under it
    /// runs its mixing table while it turns.
    Mixer,
    /// A mechanical drill: a terminal driven coaxially from its back along
    /// its facing axis (jar ponder text_1: "When given Rotational Force, a
    /// Mechanical Drill will break blocks directly in front of it"). It reads
    /// rotation and drives nothing onward; its block entity breaks the block
    /// it faces while it turns.
    Drill,
    /// A weighted ejector: a terminal driven coaxially from its back along
    /// its facing axis (jar ponder text_6: "Supply Rotational Force in order
    /// to charge it up"; text_7: "Items placed on the ejector cause it to
    /// trigger"). It reads rotation and drives nothing onward; once charged,
    /// its block entity launches the held stack to the block in front (jar
    /// ponder text_5).
    WeightedEjector,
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
            | Kind::Fan
            | Kind::Saw
            | Kind::Deployer
            | Kind::Press
            | Kind::CrushingWheel
            | Kind::Basin
            | Kind::Mixer
            | Kind::Drill
            | Kind::WeightedEjector => None,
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

/// The mixer head's visual pose, carried as the mixer's `head` block-state
/// property. The jar animates the head continuously while the mixer turns;
/// a block state can only select a static model, so a turning mixer shows the
/// head turned and a stopped one shows it at rest (a recorded simplification).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadPose {
    /// The mixer is stopped: the head hangs at rest.
    Idle,
    /// The mixer turns: the head is shown turned.
    Turning,
}

impl HeadPose {
    /// The block-state value this pose is written as.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Turning => "turning",
        }
    }
}

/// The head pose for a solved speed: at rest at exactly 0 rpm, turned
/// otherwise (the same sign rule as [`speed_class`]).
#[must_use]
pub const fn head_pose(rpm: i64) -> HeadPose {
    if rpm == 0 {
        HeadPose::Idle
    } else {
        HeadPose::Turning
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

/// One carried sawing recipe: the input item id, its guaranteed outputs
/// (item id and count; upstream chance bonus outputs are not modelled), and
/// the processing time in ticks at the base speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SawingRecipe {
    pub input: &'static str,
    pub outputs: &'static [(&'static str, u32)],
    pub time: u32,
}

/// The carried sawing table, derived from the jar's
/// `data/create/recipe/cutting/`: concrete item inputs only, every input and
/// output present in the 26.3 item registry or among this port's own items,
/// guaranteed outputs only. Generated by `tools/gen_sawing.py`; tags are
/// skipped like every other tag in this port.
mod sawing;
pub use sawing::SAWING;

/// The sawing recipe for an input item id, if one is carried.
#[must_use]
pub fn sawing_for(input: &str) -> Option<&'static SawingRecipe> {
    SAWING.iter().find(|recipe| recipe.input == input)
}

/// The saw's output slots: the most distinct guaranteed results one carried
/// recipe has.
pub const SAW_OUTPUT_SLOTS: usize = 3;

/// The saw's saved plain-data state: progress in ticks, the input stack
/// (item id, count) and its output stacks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SawState {
    pub progress: i64,
    pub input: Option<(String, u32)>,
    pub outputs: [Option<(String, u32)>; SAW_OUTPUT_SLOTS],
}

/// One saw tick: while `rotating`, an input with a carried recipe and room
/// for its guaranteed outputs advances the progress; at the recipe's time one
/// input item is consumed and its outputs are added. Returns whether the
/// saved state changed. The rate is the speed class only, the same recorded
/// deviation as the millstone.
pub fn tick_saw(state: &mut SawState, rotating: bool) -> bool {
    if !rotating {
        return false;
    }
    let Some((input_id, input_count)) = state.input.clone() else {
        return false;
    };
    let Some(recipe) = sawing_for(&input_id) else {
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

/// One carried pressing recipe: the input item id and its guaranteed outputs
/// (item id and count; upstream chance bonus outputs are not modelled).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressingRecipe {
    pub input: &'static str,
    pub outputs: &'static [(&'static str, u32)],
}

/// The carried pressing table, derived from the jar's
/// `data/create/recipe/pressing/`: concrete item inputs only, every input and
/// output present in the 26.3 item registry, guaranteed outputs only.
/// Generated by `tools/gen_pressing.py`; tags are skipped like every other
/// tag in this port.
mod pressing;
pub use pressing::PRESSING;

/// The pressing recipe for an input item id, if one is carried.
#[must_use]
pub fn pressing_for(input: &str) -> Option<&'static PressingRecipe> {
    PRESSING.iter().find(|recipe| recipe.input == input)
}

/// The press's ticks from a cold start to the product. Upstream's
/// `PressingBehaviour` runs a 240-tick cycle and applies the product when
/// `runningTicks` reaches `CYCLE / 2`; the port has one speed class, so one
/// progress per tick is the recorded rate deviation every machine has.
pub const PRESS_TIME: u32 = 120;

/// The press's output slots: the most distinct guaranteed results one
/// carried recipe has.
pub const PRESS_OUTPUT_SLOTS: usize = 1;

/// The press's saved plain-data state: progress in ticks, the input stack
/// (item id, count) and its output stacks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PressState {
    pub progress: i64,
    pub input: Option<(String, u32)>,
    pub outputs: [Option<(String, u32)>; PRESS_OUTPUT_SLOTS],
}

/// One press tick: while `rotating`, an input with a carried recipe and room
/// for its guaranteed outputs advances the progress; at [`PRESS_TIME`] one
/// input item is consumed and its outputs are added. Returns whether the
/// saved state changed. The rate is the speed class only, the same recorded
/// deviation as the millstone.
pub fn tick_press(state: &mut PressState, rotating: bool) -> bool {
    if !rotating {
        return false;
    }
    let Some((input_id, input_count)) = state.input.clone() else {
        return false;
    };
    let Some(recipe) = pressing_for(&input_id) else {
        return false;
    };
    if !can_accept(&state.outputs, recipe.outputs) {
        return false;
    }
    state.progress += 1;
    if state.progress < i64::from(PRESS_TIME) {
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

/// One carried crushing recipe: the input item id, its guaranteed outputs
/// (item id and count; upstream chance bonus outputs are not modelled) and the
/// jar's `processing_time` in ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrushingRecipe {
    pub input: &'static str,
    pub outputs: &'static [(&'static str, u32)],
    pub time: u32,
}

/// The carried crushing table, derived from the jar's
/// `data/create/recipe/crushing/`: concrete item inputs only, every input and
/// output present in the 26.3 item registry, guaranteed outputs only, each with
/// its own processing time. Generated by `tools/gen_crushing.py`; tags are
/// skipped like every other tag in this port.
mod crushing;
pub use crushing::CRUSHING;

/// The crushing recipe for an input item id, if one is carried.
#[must_use]
pub fn crushing_for(input: &str) -> Option<&'static CrushingRecipe> {
    CRUSHING.iter().find(|recipe| recipe.input == input)
}

/// The crushing wheel's output slots: the most distinct guaranteed results one
/// carried recipe has.
pub const CRUSHING_OUTPUT_SLOTS: usize = 1;

/// The crushing wheel's saved plain-data state: progress in ticks, the input
/// stack (item id, count) and its output stacks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrushingWheelState {
    pub progress: i64,
    pub input: Option<(String, u32)>,
    pub outputs: [Option<(String, u32)>; CRUSHING_OUTPUT_SLOTS],
}

/// One crushing wheel tick: while `rotating`, an input with a carried recipe
/// and room for its guaranteed outputs advances the progress; at the recipe's
/// own processing time one input item is consumed and its outputs are added.
/// Returns whether the saved state changed. The rate is the speed class only,
/// the same recorded deviation every machine has.
pub fn tick_crushing_wheel(state: &mut CrushingWheelState, rotating: bool) -> bool {
    if !rotating {
        return false;
    }
    let Some((input_id, input_count)) = state.input.clone() else {
        return false;
    };
    let Some(recipe) = crushing_for(&input_id) else {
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

/// One carried basin recipe: the item ids consumed once each per cycle (a
/// multiset - two entries with the same id need two items), the fluid it asks
/// of the basin's tank (one fluid and its millibuckets, or none), whether it
/// asks for heat, the fluid it leaves in the tank (or none), and the
/// guaranteed item outputs (item id and count; upstream chance bonuses are not
/// modelled). The mixing and compacting tables share this shape and each is
/// matched by its own function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BasinRecipe {
    pub ingredients: &'static [&'static str],
    pub fluid: Option<(&'static str, u32)>,
    /// The heat the recipe asks for: the jar's `heat_requirement`, `none`,
    /// `heated` or `superheated` ([`HeatLevel`]). A source at or above it
    /// runs the recipe.
    pub heat: HeatLevel,
    /// The fluid the recipe leaves in the basin's tank (one fluid and its
    /// millibuckets), or none.
    pub fluid_output: Option<(&'static str, u32)>,
    pub outputs: &'static [(&'static str, u32)],
}

/// A basin recipe as the mixing table matches it.
pub type MixingRecipe = BasinRecipe;

/// A basin recipe as the compacting table matches it.
pub type CompactingRecipe = BasinRecipe;

/// The carried mixing table, derived from the jar's
/// `data/create/recipe/mixing/`: concrete item ingredients, at most one
/// concrete fluid ingredient, every item present in the 26.3 registry,
/// guaranteed item outputs only. Generated by `tools/gen_mixing.py`; tags and
/// fluid results are skipped like every other tag/fluid in this port.
mod mixing;
pub use mixing::MIXING;

/// The mixing recipe `inputs` and the tank's `fluid` satisfy, if one is
/// carried. Matching is a multiset: each ingredient needs its own item, so
/// two entries of one id need two items; a recipe that asks a fluid needs the
/// tank to hold that fluid, at least its amount. The first carried recipe that
/// matches wins (the table is sorted, so the choice is deterministic).
#[must_use]
pub fn mixing_for(
    inputs: &[Option<(String, u32)>],
    fluid: Option<&(String, u32)>,
) -> Option<&'static MixingRecipe> {
    MIXING
        .iter()
        .find(|recipe| satisfies(recipe.ingredients, recipe.fluid, inputs, fluid))
}

/// Whether `inputs` hold every ingredient of a recipe (one item each) and
/// `fluid` the fluid it asks, in enough millibuckets.
fn satisfies(
    ingredients: &[&str],
    asked_fluid: Option<(&str, u32)>,
    inputs: &[Option<(String, u32)>],
    fluid: Option<&(String, u32)>,
) -> bool {
    if let Some((asked, amount)) = asked_fluid {
        match fluid {
            Some((held, have)) if held == asked && *have >= amount => {}
            _ => return false,
        }
    }
    let mut remaining: Vec<u32> = inputs
        .iter()
        .map(|slot| slot.as_ref().map_or(0, |(_, count)| *count))
        .collect();
    for ingredient in ingredients {
        let Some(index) = first_match(inputs, &remaining, ingredient) else {
            return false;
        };
        remaining[index] -= 1;
    }
    true
}

/// The first slot holding `ingredient` with a remaining item, if any.
fn first_match(
    inputs: &[Option<(String, u32)>],
    remaining: &[u32],
    ingredient: &str,
) -> Option<usize> {
    inputs.iter().enumerate().find_map(|(index, slot)| {
        let (id, _) = slot.as_ref()?;
        (id.as_str() == ingredient && remaining[index] > 0).then_some(index)
    })
}

/// Consumes one item of each ingredient from `inputs`, the same slots
/// [`satisfies`] matched.
fn consume(ingredients: &[&str], inputs: &mut [Option<(String, u32)>]) {
    for ingredient in ingredients {
        let remaining: Vec<u32> = inputs
            .iter()
            .map(|slot| slot.as_ref().map_or(0, |(_, count)| *count))
            .collect();
        let Some(index) = first_match(inputs, &remaining, ingredient) else {
            continue;
        };
        match inputs[index].as_mut() {
            Some((_, count)) if *count > 1 => *count -= 1,
            _ => inputs[index] = None,
        }
    }
}

/// Takes a recipe's fluid out of the tank, if it asks one.
fn consume_fluid(asked_fluid: Option<(&str, u32)>, tank: &mut Option<(String, u32)>) {
    let Some((_, asked)) = asked_fluid else {
        return;
    };
    if let Some((_, held)) = tank {
        *held = held.saturating_sub(asked);
        if *held == 0 {
            *tank = None;
        }
    }
}

/// Whether `id` is an ingredient of any carried mixing recipe.
#[must_use]
pub fn is_mixing_ingredient(id: &str) -> bool {
    MIXING.iter().any(|recipe| recipe.ingredients.contains(&id))
}

/// Whether `id` is an ingredient of any carried basin recipe (what the basin's
/// click admits into its input slots): mixing or compacting.
#[must_use]
pub fn is_basin_ingredient(id: &str) -> bool {
    is_mixing_ingredient(id)
        || COMPACTING
            .iter()
            .any(|recipe| recipe.ingredients.contains(&id))
}

/// The basin's input slots: every ingredient of a carried recipe fits.
pub const BASIN_INPUT_SLOTS: usize = 4;

/// The basin's output slots: the most distinct guaranteed results one carried
/// mixing recipe has.
pub const BASIN_OUTPUT_SLOTS: usize = 1;

/// Ticks one mixing cycle takes. Port constant: the jar's mixing recipes carry
/// no time field and upstream's cycle lives in its Java code, which is not
/// read clean-room (the same recorded rate deviation as the other machines).
pub const MIXING_TIME: u32 = 100;

/// The basin's saved plain-data state: progress in ticks, the input stacks,
/// its output stacks and the tank.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BasinState {
    pub progress: i64,
    pub inputs: [Option<(String, u32)>; BASIN_INPUT_SLOTS],
    pub outputs: [Option<(String, u32)>; BASIN_OUTPUT_SLOTS],
    /// The tank: one fluid at a time as (fluid id, millibuckets), or none.
    pub tank: Option<(String, u32)>,
}

/// The basin's tank capacity in millibuckets: one bucket. Port constant: the
/// jar's mixing recipes carry only the fluid amounts they ask, and upstream's
/// tank size is code-side (the same recorded deviation as [`MIXING_TIME`]).
pub const BASIN_TANK_CAPACITY: u32 = 1000;

/// Puts `amount` of `fluid` into `tank`, up to [`BASIN_TANK_CAPACITY`]; a tank
/// holding another fluid takes nothing. Returns how much went in.
pub fn tank_insert(tank: &mut Option<(String, u32)>, fluid: &str, amount: u32) -> u32 {
    match tank {
        Some((held, count)) if held == fluid => {
            let taken = amount.min(BASIN_TANK_CAPACITY.saturating_sub(*count));
            *count += taken;
            taken
        }
        Some(_) => 0,
        None => {
            let taken = amount.min(BASIN_TANK_CAPACITY);
            *tank = Some((fluid.to_owned(), taken));
            taken
        }
    }
}

/// Whether `tank` can take `amount` more of `fluid`: it is empty or holds the
/// same fluid, with that much capacity left (a recipe's fluid output is added
/// whole or not at all).
fn tank_can_take(tank: &Option<(String, u32)>, fluid: &str, amount: u32) -> bool {
    let room = match tank {
        Some((held, count)) if held.as_str() == fluid => BASIN_TANK_CAPACITY.saturating_sub(*count),
        Some(_) => return false,
        None => BASIN_TANK_CAPACITY,
    };
    room >= amount
}

/// Takes up to `amount` out of `tank`. Returns what came out.
pub fn tank_extract(tank: &mut Option<(String, u32)>, amount: u32) -> Option<(String, u32)> {
    let (fluid, held) = tank.as_mut()?;
    let taken = amount.min(*held);
    let out = (fluid.clone(), taken);
    *held -= taken;
    if *held == 0 {
        *tank = None;
    }
    Some(out)
}

/// Whether a block id is a heat source for the basin. The jar's
/// `data/create/tags/block/passive_boiler_heaters.json` names its hot blocks:
/// the Blaze Burner (not landed here), `minecraft:magma_block`,
/// `minecraft:lava`, the `minecraft:campfires` tag and the `minecraft:fire`
/// tag. This port reads the vanilla members of those entries (the two blaze
/// burner ids are the recorded gap).
#[must_use]
pub fn is_heat_source(name: &str) -> bool {
    const HOT: [&str; 6] = [
        "minecraft:magma_block",
        "minecraft:lava",
        "minecraft:campfire",
        "minecraft:soul_campfire",
        "minecraft:fire",
        "minecraft:soul_fire",
    ];
    HOT.contains(&name)
}

/// How hot a heat source is. The jar's `heat_requirement` has three values
/// (`none`, `heated`, `superheated`), and a hotter source satisfies a cooler
/// ask: a blaze burner fed ordinary fuel is `Heated`, one fed a blaze cake is
/// `Superheated`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeatLevel {
    /// No heat at all.
    #[default]
    None,
    /// The jar's `heated`: a fed blaze burner's ordinary flame.
    Heated,
    /// The jar's `superheated`: a blaze burner fed a blaze cake.
    Superheated,
}

impl HeatLevel {
    /// The name the readouts print.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            HeatLevel::None => "none",
            HeatLevel::Heated => "heated",
            HeatLevel::Superheated => "superheated",
        }
    }

    /// Whether a source at this level runs a recipe that asks `required`.
    #[must_use]
    pub fn satisfies(self, required: HeatLevel) -> bool {
        self >= required
    }
}

/// What a blaze burner is burning: an ordinary furnace fuel or the jar's
/// special blaze cake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurnerFuel {
    /// A furnace fuel, burning for the game's own burn time.
    Regular,
    /// A blaze cake: the jar's `superheated_blaze_burner_fuels` entry.
    Special,
}

impl BurnerFuel {
    /// The name the readout prints and the saved compound keeps.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            BurnerFuel::Regular => "regular",
            BurnerFuel::Special => "special",
        }
    }

    /// The fuel `text` names, or None for an unknown one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "regular" => Some(BurnerFuel::Regular),
            "special" => Some(BurnerFuel::Special),
            _ => None,
        }
    }
}

/// The blaze burner's saved plain-data state: the ticks of fuel left and what
/// is burning.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BurnerState {
    /// Ticks of fuel left; 0 when nothing burns.
    pub burn: i64,
    /// What is burning, or none.
    pub fuel: Option<BurnerFuel>,
}

impl BurnerState {
    /// The heat this burner gives: none when nothing burns, otherwise the
    /// level of its fuel.
    #[must_use]
    pub fn heat(&self) -> HeatLevel {
        if self.burn <= 0 {
            return HeatLevel::None;
        }
        match self.fuel {
            Some(BurnerFuel::Regular) => HeatLevel::Heated,
            Some(BurnerFuel::Special) => HeatLevel::Superheated,
            None => HeatLevel::None,
        }
    }
}

/// The blaze cake item id.
pub const BLAZE_CAKE: &str = "create_reborn:blaze_cake";

/// Ticks a blaze cake burns: the jar's own
/// `data/create/data_maps/item/superheated_blaze_burner_fuels.json` (`3200`).
pub const BLAZE_CAKE_BURN: i64 = 3200;

/// What a stack in a burner's fuel slot burns as and for how long, or None
/// when it is no fuel: a blaze cake is the special fuel at
/// [`BLAZE_CAKE_BURN`]; anything the game gives a furnace burn time
/// (`furnace_burn`) is a regular fuel for that long.
#[must_use]
pub fn burner_fuel(id: &str, furnace_burn: Option<i32>) -> Option<(BurnerFuel, i64)> {
    if id == BLAZE_CAKE {
        return Some((BurnerFuel::Special, BLAZE_CAKE_BURN));
    }
    let ticks = furnace_burn?;
    (ticks > 0).then_some((BurnerFuel::Regular, i64::from(ticks)))
}

/// One burner tick: a burning fuel loses a tick and goes out at zero; with
/// nothing burning one `available` fuel is taken instead. Returns whether a
/// fuel item was consumed (the glue takes it out of the slot).
pub fn tick_burner(state: &mut BurnerState, available: Option<(BurnerFuel, i64)>) -> bool {
    if state.burn > 0 {
        state.burn -= 1;
        if state.burn == 0 {
            state.fuel = None;
        }
        return false;
    }
    let Some((fuel, ticks)) = available else {
        return false;
    };
    state.fuel = Some(fuel);
    state.burn = ticks;
    true
}

/// Whether a basin's mixing runs: while the basin itself is driven (the
/// port's recorded deviation from upstream, whose basin has no rotation of
/// its own), or while the mechanical mixer directly above it turns (the
/// upstream pairing: jar ponder "With a Mixer and Basin, some Crafting
/// Recipes can be automated"). An idle mixer adds nothing.
#[must_use]
pub fn mixing_drive(basin_driven: bool, mixer_above: Option<bool>) -> bool {
    basin_driven || mixer_above.unwrap_or(false)
}

/// One basin tick: while `rotating`, inputs and tank fluid that satisfy a
/// carried mixing recipe and room for its guaranteed outputs advance the
/// progress; at [`MIXING_TIME`] one item of each ingredient and the recipe's
/// fluid are consumed and the outputs are added. A recipe that asks for heat
/// only runs while `heat` satisfies its requirement. Returns whether the
/// saved state changed. The rate is the speed class only, the same recorded
/// deviation every machine has.
pub fn tick_basin(state: &mut BasinState, rotating: bool, heat: HeatLevel) -> bool {
    let recipe = mixing_for(&state.inputs, state.tank.as_ref());
    tick_basin_cycle(state, rotating, heat, MIXING_TIME, recipe)
}

/// One basin cycle shared by mixing and compacting: while `running` and with a
/// matched `recipe` whose heat (if it asks any) is satisfied and whose
/// guaranteed outputs and fluid output fit, advance the progress; at `time`
/// consume the ingredients and fluid and add the outputs. Returns whether the
/// saved state changed.
fn tick_basin_cycle(
    state: &mut BasinState,
    running: bool,
    heat: HeatLevel,
    time: u32,
    recipe: Option<&BasinRecipe>,
) -> bool {
    if !running {
        return false;
    }
    let Some(recipe) = recipe else {
        return false;
    };
    if !heat.satisfies(recipe.heat) {
        return false;
    }
    if !can_accept(&state.outputs, recipe.outputs) {
        return false;
    }
    let fluid_output = recipe.fluid_output;
    if fluid_output.is_some_and(|(fluid, amount)| !tank_can_take(&state.tank, fluid, amount)) {
        return false;
    }
    state.progress += 1;
    if state.progress < i64::from(time) {
        return true;
    }
    state.progress = 0;
    consume(recipe.ingredients, &mut state.inputs);
    consume_fluid(recipe.fluid, &mut state.tank);
    if let Some((fluid, amount)) = recipe.fluid_output {
        tank_insert(&mut state.tank, fluid, amount);
    }
    add_outputs(&mut state.outputs, recipe.outputs);
    true
}

/// The carried compacting table, derived from the jar's
/// `data/create/recipe/compacting/`: concrete item ingredients, at most one
/// concrete fluid ingredient, every item present in the 26.3 registry,
/// guaranteed item outputs only. Generated by `tools/gen_compacting.py`.
mod compacting;
pub use compacting::COMPACTING;

/// The compacting recipe `inputs` and the tank's `fluid` satisfy, if one is
/// carried (the same multiset match as [`mixing_for`]).
#[must_use]
pub fn compacting_for(
    inputs: &[Option<(String, u32)>],
    fluid: Option<&(String, u32)>,
) -> Option<&'static CompactingRecipe> {
    COMPACTING
        .iter()
        .find(|recipe| satisfies(recipe.ingredients, recipe.fluid, inputs, fluid))
}

/// Ticks one compacting cycle takes. Port constant: the jar's compacting
/// recipes carry no time field and upstream's press cycle lives in its Java
/// code, which is not read clean-room (the same recorded rate deviation as
/// [`MIXING_TIME`]).
pub const COMPACTING_TIME: u32 = 100;

/// One compacting tick: while a driven press squeezes the basin, inputs and
/// tank fluid that satisfy a carried compacting recipe and room for its
/// guaranteed outputs advance the progress; at [`COMPACTING_TIME`] one item of
/// each ingredient and the recipe's fluid are consumed and the outputs are
/// added. Returns whether the saved state changed.
pub fn tick_compacting(state: &mut BasinState, pressing: bool, heat: HeatLevel) -> bool {
    let recipe = compacting_for(&state.inputs, state.tank.as_ref());
    tick_basin_cycle(state, pressing, heat, COMPACTING_TIME, recipe)
}

/// The mechanical drill's ticks from a fresh target to a break. Port
/// constant: upstream's mining speed scales with the rotational input and the
/// block's hardness (jar ponder text_2: "Its mining speed depends on the
/// Rotational Input"), neither of which this port models - the same one-speed
/// deviation every machine here has.
pub const DRILL_TIME: u32 = 60;

/// The drill's output slots: how many distinct drops its container holds
/// before the rest spills into the world.
pub const DRILL_OUTPUT_SLOTS: usize = 4;

/// The drill's saved plain-data state: progress in ticks, the block id it is
/// working on, and the collected drops.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrillState {
    pub progress: i64,
    pub target: Option<String>,
    pub outputs: [Option<(String, u32)>; DRILL_OUTPUT_SLOTS],
}

/// One drill tick's outcome for the glue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrillTick {
    /// No target, or the drill is not turning: nothing advances.
    Idle,
    /// The drill advanced toward its target.
    Working,
    /// The target reached its time: the glue breaks the block this tick.
    Break,
}

/// One drill tick against the block in front (`target`, None for air or an
/// unreadable position). While `rotating` and a target exists, progress
/// advances; a changed target restarts it, and reaching [`DRILL_TIME`]
/// returns [`DrillTick::Break`] with the progress reset for the next block.
pub fn tick_drill(state: &mut DrillState, rotating: bool, target: Option<&str>) -> DrillTick {
    let Some(target) = target else {
        state.progress = 0;
        state.target = None;
        return DrillTick::Idle;
    };
    if state.target.as_deref() != Some(target) {
        state.target = Some(target.to_owned());
        state.progress = 0;
    }
    if !rotating {
        return DrillTick::Idle;
    }
    state.progress += 1;
    if state.progress < i64::from(DRILL_TIME) {
        return DrillTick::Working;
    }
    state.progress = 0;
    DrillTick::Break
}

/// Stores the drops into the drill's outputs: a drop merges into a matching
/// slot under a stack's 64, or takes an empty one. Returns what did not fit,
/// so the glue can spill it into the world instead of losing it.
pub fn drill_add(
    outputs: &mut [Option<(String, u32)>; DRILL_OUTPUT_SLOTS],
    drops: &[(String, u32)],
) -> Vec<(String, u32)> {
    let mut left = Vec::new();
    for (id, mut count) in drops.iter().cloned() {
        for slot in outputs.iter_mut() {
            match slot {
                Some((held, held_count)) if *held == id && *held_count < 64 => {
                    let taken = (64 - *held_count).min(count);
                    *held_count += taken;
                    count -= taken;
                }
                None => {
                    let taken = count.min(64);
                    *slot = Some((id.clone(), taken));
                    count -= taken;
                }
                _ => {}
            }
            if count == 0 {
                break;
            }
        }
        if count > 0 {
            left.push((id, count));
        }
    }
    left
}

/// The deployer's ticks between two activations. Port constant: upstream's
/// activation timer is code-side and not read clean-room.
pub const DEPLOYER_CYCLE: i64 = 20;

/// The deployer's damage per attack. Port constant: upstream attacks through
/// a fake player whose damage comes from the held item's attack attributes
/// (Java), which are not read clean-room. The in-game assertion pins one hit
/// on a chicken (4.0 -> 2.0).
pub const DEPLOYER_ATTACK_DAMAGE: f32 = 2.0;

/// How the deployer imitates a player click. Upstream toggles it with a
/// wrench (the port ships `create_reborn:wrench` since slice 30); the
/// `/crb deployer mode` command stays as a read/write aid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeployerMode {
    /// Right-click imitation: apply a carried recipe, place a block item into
    /// a replaceable target, or use the held item on the target.
    #[default]
    Use,
    /// Left-click imitation: break the target with the held item as the tool.
    Harvest,
}

impl DeployerMode {
    /// The name the readout prints and the command accepts.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            DeployerMode::Use => "use",
            DeployerMode::Harvest => "harvest",
        }
    }

    /// The mode `text` names, or None for an unknown one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "use" => Some(DeployerMode::Use),
            "harvest" => Some(DeployerMode::Harvest),
            _ => None,
        }
    }

    /// The next mode in the wrench cycle: a wrench click flips between
    /// imitating a right-click and a left-click (jar ponder text_2: "Using a
    /// Wrench, it can be set to imitate a Left-click instead").
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            DeployerMode::Use => DeployerMode::Harvest,
            DeployerMode::Harvest => DeployerMode::Use,
        }
    }
}

/// The deployer's saved plain-data state: the stack in its hand, the ticks
/// left before it may activate again, the click mode, the filter item that
/// narrows what the hand may hold, and the overflow a non-matching hand is
/// pushed into.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeployerState {
    pub hand: Option<(String, u32)>,
    pub cooldown: i64,
    pub mode: DeployerMode,
    /// The filter stack's item id (jar ponder text_12..15). When set, the
    /// deployer uses only a matching hand stack, and automation may insert
    /// only a matching one.
    pub filter: Option<String>,
    /// The overflow: a hand stack moved out because it misses the filter.
    /// Automation extracts it; the deployer does not activate while it holds
    /// something (upstream's `overflowItems` list; this port keeps one slot).
    pub overflow: Option<(String, u32)>,
}

/// What the deployer's left-click meets in its target cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeployerEntity {
    /// No living entity there: the block behind the cell is the target.
    #[default]
    None,
    /// A living entity a hit would land on now.
    Hurtable,
    /// A living entity still in its hurt cooldown: a click would do nothing.
    Invulnerable,
}

/// What the glue read about the deployer's hand and the block two cells ahead.
#[derive(Clone, Copy, Debug)]
pub struct DeployerTarget<'a> {
    /// The target block: its id, rotation axis and speed class.
    pub target: (&'a str, Axis, &'a str),
    /// Whether the target state accepts a placed block (air and friends).
    pub replaceable: bool,
    /// The default state text of the block the held item places, when the
    /// held item is a block item.
    pub held_block: Option<&'a str>,
    /// The living entity in the target cell, as a left-click meets it.
    pub entity: DeployerEntity,
}

/// What one deployer tick did.
#[derive(Clone, Debug, PartialEq)]
pub enum DeployerTick {
    Idle,
    /// The target block is written with this exact state, then one item is
    /// consumed from the hand.
    Applied {
        state: String,
    },
    /// The glue uses the held item on the target through the engine's
    /// right-click path.
    Use,
    /// The glue breaks the target with the held item as the tool.
    Harvest,
    /// The glue hurts the entity in the target cell with the held stack for
    /// this much damage.
    Attack {
        damage: f32,
    },
    /// The hand stack misses the filter: it moved into the overflow, and the
    /// glue writes both slots. The deployer waits until automation extracts it.
    Eject,
}

/// One deployer tick: a rotating deployer acts on the block two cells along
/// its facing once per [`DEPLOYER_CYCLE`]. `powered` is the deployer's
/// redstone input (upstream's `redstoneLocked`): a powered deployer waits
/// without activating, and its cycle keeps running (the check sits where
/// upstream's `start()` would run, after the timer and the overflow sweep). A
/// set filter narrows it to a matching hand stack, and a non-matching one is
/// pushed into the overflow (which automation extracts; nothing activates
/// while it is full). In
/// [`DeployerMode::Use`] it applies a carried recipe,
/// places the held block item into a replaceable target, or uses the held
/// item; in [`DeployerMode::Harvest`] it attacks the living entity in the
/// target cell (the mob half of a left-click) or breaks the target with the
/// held item as the tool. The cooldown restarts here for an action the glue
/// then performs: when the action is refused the glue restores the previous
/// state, so nothing is consumed and the next tick retries.
pub fn tick_deployer(
    state: &mut DeployerState,
    rotating: bool,
    powered: bool,
    target: Option<DeployerTarget<'_>>,
) -> DeployerTick {
    if !rotating {
        return DeployerTick::Idle;
    }
    if state.cooldown > 0 {
        state.cooldown -= 1;
        return DeployerTick::Idle;
    }
    if state.overflow.is_some() {
        // The jar hint "full_deployer": the deployer cannot activate while
        // excess items wait in its overflow.
        return DeployerTick::Idle;
    }
    let Some((held, count)) = state.hand.clone() else {
        return DeployerTick::Idle;
    };
    if state.filter.as_deref().is_some_and(|filter| filter != held) {
        // The jar ponder text_13: a filtered deployer activates only while
        // holding a matching item. A non-matching stack is pushed into the
        // overflow (upstream's `overflowItems`) instead of waiting in hand.
        state.overflow = Some((held, count));
        state.hand = None;
        return DeployerTick::Eject;
    }
    let Some(facts) = target else {
        return DeployerTick::Idle;
    };
    if powered {
        // Upstream's `redstoneLocked` skips `start()`: the check sits after
        // the cycle timer and the overflow sweep, so a powered deployer keeps
        // its cycle running and still sweeps its hand, but does not activate.
        return DeployerTick::Idle;
    }
    if state.mode == DeployerMode::Harvest {
        return match facts.entity {
            DeployerEntity::Hurtable => {
                state.cooldown = DEPLOYER_CYCLE;
                DeployerTick::Attack {
                    damage: DEPLOYER_ATTACK_DAMAGE,
                }
            }
            DeployerEntity::Invulnerable => DeployerTick::Idle,
            DeployerEntity::None => {
                state.cooldown = DEPLOYER_CYCLE;
                DeployerTick::Harvest
            }
        };
    }
    let (target, axis, speed) = facts.target;
    if let Some(applied) = deployer::application_for(target, &held) {
        state.hand = if count > 1 {
            Some((held, count - 1))
        } else {
            None
        };
        state.cooldown = DEPLOYER_CYCLE;
        return DeployerTick::Applied {
            state: deployer::applied_state(applied, axis, speed),
        };
    }
    if let (Some(block), true) = (facts.held_block, facts.replaceable) {
        state.hand = if count > 1 {
            Some((held, count - 1))
        } else {
            None
        };
        state.cooldown = DEPLOYER_CYCLE;
        return DeployerTick::Applied {
            state: block.to_owned(),
        };
    }
    if facts.held_block.is_some() {
        // A block item is only placed into a replaceable cell: it never
        // right-clicks the target to place against its face.
        return DeployerTick::Idle;
    }
    state.cooldown = DEPLOYER_CYCLE;
    DeployerTick::Use
}

/// Whether a deployer carrying `filter` refuses the extraction of `item`:
/// the jar ponder text_15 says "...and only non-matching items will be
/// extracted" (upstream `DeployerItemHandler.extractItem` refuses a stack
/// matching the filter). An unfiltered deployer extracts anything.
#[must_use]
pub fn deployer_extract_refused(filter: Option<&str>, item: &str) -> bool {
    filter.is_some_and(|filter| filter == item)
}

/// The deployer's carried item applications (the jar's `item_application`
/// recipes plus the encasing upstream performs in code).
mod deployer;

/// Whether every result fits the output slots (same-id merge with room, then
/// empty slots).
fn can_accept<const N: usize>(
    outputs: &[Option<(String, u32)>; N],
    results: &[(&str, u32)],
) -> bool {
    let mut probe: [Option<(String, u32)>; N] = std::array::from_fn(|_| None);
    probe.clone_from(outputs);
    results
        .iter()
        .all(|(id, count)| add_one(&mut probe, id, *count))
}

/// Adds every result to the output slots, as [`can_accept`] proved they fit.
fn add_outputs<const N: usize>(outputs: &mut [Option<(String, u32)>; N], results: &[(&str, u32)]) {
    for (id, count) in results {
        add_one(outputs, id, *count);
    }
}

/// One result into the first same-id slot with room, else the first empty
/// slot. A slot holds one stack (64).
fn add_one<const N: usize>(slots: &mut [Option<(String, u32)>; N], id: &str, count: u32) -> bool {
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

/// A depot's single held stack (item id, count).
pub type DepotSlot = Option<(String, u32)>;

/// Offers `incoming` to `slot`, up to `limit` items of one stack, returning
/// what could not be inserted. A different item is refused entirely.
///
/// Jar ponder `create.ponder.depot.text_2`: "Right-Click to manually place or
/// remove Items from it".
pub fn depot_insert(
    slot: &mut DepotSlot,
    incoming: Option<&(String, u32)>,
    limit: u32,
) -> Option<(String, u32)> {
    let (id, count) = incoming?;
    if *count == 0 || limit == 0 {
        return incoming.cloned();
    }
    match slot {
        None => {
            let taken = (*count).min(limit);
            *slot = Some((id.clone(), taken));
            (taken < *count).then(|| (id.clone(), *count - taken))
        }
        Some((held_id, held_count)) if held_id == id && *held_count < limit => {
            let taken = (*count).min(limit - *held_count);
            *held_count += taken;
            (taken < *count).then(|| (id.clone(), *count - taken))
        }
        _ => incoming.cloned(),
    }
}

/// Empties `slot` into the player's hand, returning the stack taken.
pub fn depot_take(slot: &mut DepotSlot) -> Option<(String, u32)> {
    slot.take()
}

/// Ticks of rotational force a weighted ejector needs before it can fire.
/// Port constant, mirroring jar ponder `create.ponder.weighted_ejector.text_6`
/// ("Supply Rotational Force in order to charge it up").
pub const EJECTOR_CHARGE_TICKS: i64 = 30;
/// Ticks after an ejection before the next charge can fire.
pub const EJECTOR_COOLDOWN_TICKS: i64 = 20;

/// A weighted ejector's saved charge and post-ejection cooldown, in ticks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeightedEjectorState {
    pub charge: i64,
    pub cooldown: i64,
}

/// The outcome of one weighted ejector tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EjectorTick {
    /// Nothing happened: idle, cooling down, or charging without an item.
    Idle,
    /// Rotational force is building the charge.
    Charging,
    /// Fully charged and holding an item: launch the stack now.
    Eject,
}

/// One weighted ejector tick: charge only while `rotating`, and fire once
/// when charged and `has_item`; then cool down before another charge.
/// Jar ponder `create.ponder.weighted_ejector.text_6` ("Supply Rotational
/// Force in order to charge it up") and `text_7` ("Items placed on the
/// ejector cause it to trigger").
#[must_use]
pub fn tick_weighted_ejector(
    state: &mut WeightedEjectorState,
    rotating: bool,
    has_item: bool,
) -> EjectorTick {
    if state.cooldown > 0 {
        state.cooldown -= 1;
        return EjectorTick::Idle;
    }
    if !rotating {
        state.charge = 0;
        return EjectorTick::Idle;
    }
    if state.charge < EJECTOR_CHARGE_TICKS {
        state.charge += 1;
    }
    if state.charge >= EJECTOR_CHARGE_TICKS && has_item {
        state.charge = 0;
        state.cooldown = EJECTOR_COOLDOWN_TICKS;
        return EjectorTick::Eject;
    }
    EjectorTick::Charging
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
    fn head_pose_turns_exactly_while_the_mixer_turns() {
        assert_eq!(head_pose(0), HeadPose::Idle);
        assert_eq!(head_pose(MOTOR_RPM), HeadPose::Turning);
        assert_eq!(head_pose(-MOTOR_RPM), HeadPose::Turning);
        assert_eq!(HeadPose::Idle.as_str(), "idle");
        assert_eq!(HeadPose::Turning.as_str(), "turning");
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

    fn saw(input: Option<(&str, u32)>) -> SawState {
        SawState {
            input: input.map(|(id, count)| (id.to_owned(), count)),
            ..SawState::default()
        }
    }

    #[test]
    fn a_saw_cuts_after_the_recipe_time() {
        // bamboo_planks -> bamboo_mosaic, the jar's 20-tick cutting recipe.
        let mut state = saw(Some(("minecraft:bamboo_planks", 2)));
        for tick in 1..=19 {
            assert!(tick_saw(&mut state, true), "tick {tick} advanced");
        }
        assert_eq!(state.progress, 19);
        assert_eq!(state.input, Some(("minecraft:bamboo_planks".into(), 2)));
        assert_eq!(state.outputs, [None, None, None]);
        assert!(tick_saw(&mut state, true));
        assert_eq!(state.progress, 0, "a finished cycle restarts");
        assert_eq!(state.input, Some(("minecraft:bamboo_planks".into(), 1)));
        assert_eq!(
            state.outputs[0],
            Some(("minecraft:bamboo_mosaic".into(), 1))
        );
    }

    #[test]
    fn the_sawing_table_carries_concrete_recipes() {
        let bamboo = sawing_for("minecraft:bamboo_planks").expect("bamboo planks is carried");
        assert_eq!(bamboo.outputs, &[("minecraft:bamboo_mosaic", 1)]);
        assert_eq!(bamboo.time, 20);
        let alloy = sawing_for("create_reborn:andesite_alloy").expect("andesite alloy is carried");
        assert_eq!(alloy.outputs, &[("create_reborn:shaft", 6)]);
        assert_eq!(alloy.time, 200);
    }

    #[test]
    fn the_sawing_table_carries_no_unknown_input() {
        assert_eq!(sawing_for("minecraft:stone"), None);
        assert_eq!(sawing_for("create_reborn:cogwheel"), None);
    }

    #[test]
    fn the_sawing_table_is_sorted_unique_and_fits_the_outputs() {
        assert!(!SAWING.is_empty(), "the sawing table is carried");
        for pair in SAWING.windows(2) {
            assert!(
                pair[0].input < pair[1].input,
                "{} should sort before {}",
                pair[0].input,
                pair[1].input
            );
        }
        for recipe in SAWING {
            assert!(!recipe.outputs.is_empty(), "{} has no output", recipe.input);
            assert!(
                recipe.outputs.len() <= SAW_OUTPUT_SLOTS,
                "{} has more distinct outputs than the saw has slots",
                recipe.input
            );
            assert!(recipe.time > 0, "{} takes no time", recipe.input);
        }
    }

    #[test]
    fn a_stopped_saw_does_not_cut() {
        let mut state = saw(Some(("minecraft:bamboo_planks", 2)));
        for _ in 0..60 {
            assert!(!tick_saw(&mut state, false));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.outputs, [None, None, None]);
    }

    #[test]
    fn a_saw_without_input_does_nothing() {
        let mut state = SawState::default();
        assert!(!tick_saw(&mut state, true));
        assert_eq!(state, SawState::default());
    }

    #[test]
    fn an_input_without_a_cutting_recipe_does_not_cut() {
        let mut state = saw(Some(("minecraft:stone", 1)));
        assert!(!tick_saw(&mut state, true));
        assert_eq!(state.progress, 0);
    }

    #[test]
    fn a_second_batch_merges_into_the_saw_output() {
        let mut state = SawState {
            progress: 19,
            outputs: [Some(("minecraft:bamboo_mosaic".into(), 1)), None, None],
            ..saw(Some(("minecraft:bamboo_planks", 1)))
        };
        assert!(tick_saw(&mut state, true));
        assert_eq!(
            state.outputs[0],
            Some(("minecraft:bamboo_mosaic".into(), 2))
        );
        assert_eq!(state.input, None, "the last input item was consumed");
    }

    #[test]
    fn a_full_saw_output_holds_the_progress() {
        // Every output slot is full of a different item, so no result fits.
        let mut state = SawState {
            outputs: [
                Some(("minecraft:bamboo_mosaic".into(), 64)),
                Some(("minecraft:bone_meal".into(), 64)),
                Some(("minecraft:flint".into(), 64)),
            ],
            ..saw(Some(("minecraft:bamboo_planks", 1)))
        };
        for _ in 0..60 {
            assert!(!tick_saw(&mut state, true));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.input, Some(("minecraft:bamboo_planks".into(), 1)));
    }

    #[test]
    fn a_saw_reads_rotation_from_a_shaft_and_drives_nothing() {
        // motor (axis x) -> shaft -> saw; a shaft coaxially past the saw is
        // not driven: the saw is a terminal (it cuts, it does not turn).
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::Saw,
                axis: Axis::X,
            },
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }

    fn press(input: Option<(&str, u32)>) -> PressState {
        PressState {
            input: input.map(|(id, count)| (id.to_owned(), count)),
            ..PressState::default()
        }
    }

    #[test]
    fn a_press_forms_the_product_after_the_press_time() {
        // minecraft:dirt -> minecraft:dirt_path, a carried pressing recipe.
        let mut state = press(Some(("minecraft:dirt", 2)));
        for tick in 1..PRESS_TIME {
            assert!(tick_press(&mut state, true), "tick {tick} advanced");
        }
        assert_eq!(state.progress, i64::from(PRESS_TIME) - 1);
        assert_eq!(state.input, Some(("minecraft:dirt".into(), 2)));
        assert_eq!(state.outputs, [None]);
        assert!(tick_press(&mut state, true));
        assert_eq!(state.progress, 0, "a finished cycle restarts");
        assert_eq!(state.input, Some(("minecraft:dirt".into(), 1)));
        assert_eq!(state.outputs[0], Some(("minecraft:dirt_path".into(), 1)));
    }

    #[test]
    fn the_pressing_table_carries_concrete_vanilla_recipes() {
        let dirt = pressing_for("minecraft:dirt").expect("dirt is carried");
        assert_eq!(dirt.outputs, &[("minecraft:dirt_path", 1)]);
        let cane = pressing_for("minecraft:sugar_cane").expect("sugar cane is carried");
        assert_eq!(cane.outputs, &[("minecraft:paper", 1)]);
    }

    #[test]
    fn the_pressing_table_carries_no_unknown_input() {
        assert_eq!(pressing_for("minecraft:stone"), None);
        assert_eq!(pressing_for("create_reborn:andesite_alloy"), None);
    }

    #[test]
    fn the_pressing_table_is_sorted_unique_and_fits_the_outputs() {
        assert!(!PRESSING.is_empty(), "the pressing table is carried");
        for pair in PRESSING.windows(2) {
            assert!(
                pair[0].input < pair[1].input,
                "{} should sort before {}",
                pair[0].input,
                pair[1].input
            );
        }
        for recipe in PRESSING {
            assert!(!recipe.outputs.is_empty(), "{} has no output", recipe.input);
            assert!(
                recipe.outputs.len() <= PRESS_OUTPUT_SLOTS,
                "{} has more distinct outputs than the press has slots",
                recipe.input
            );
        }
    }

    #[test]
    fn a_stopped_press_does_not_press() {
        let mut state = press(Some(("minecraft:dirt", 2)));
        for _ in 0..60 {
            assert!(!tick_press(&mut state, false));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.outputs, [None]);
    }

    #[test]
    fn a_press_without_input_does_nothing() {
        let mut state = PressState::default();
        assert!(!tick_press(&mut state, true));
        assert_eq!(state, PressState::default());
    }

    #[test]
    fn an_input_without_a_pressing_recipe_does_not_press() {
        let mut state = press(Some(("minecraft:stone", 1)));
        assert!(!tick_press(&mut state, true));
        assert_eq!(state.progress, 0);
    }

    #[test]
    fn a_full_press_output_holds_the_progress() {
        let mut state = PressState {
            outputs: [Some(("minecraft:dirt_path".into(), 64))],
            ..press(Some(("minecraft:dirt", 1)))
        };
        for _ in 0..60 {
            assert!(!tick_press(&mut state, true));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.input, Some(("minecraft:dirt".into(), 1)));
    }

    #[test]
    fn a_press_reads_rotation_from_a_shaft_and_drives_nothing() {
        // motor (axis x) -> shaft -> press; a shaft coaxially past the press
        // is not driven: the press is a terminal (it presses, it does not
        // turn).
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::Press,
                axis: Axis::X,
            },
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }

    fn crushing(input: Option<(&str, u32)>) -> CrushingWheelState {
        CrushingWheelState {
            input: input.map(|(id, count)| (id.to_owned(), count)),
            ..CrushingWheelState::default()
        }
    }

    #[test]
    fn a_crushing_wheel_forms_the_product_after_the_recipe_time() {
        // minecraft:gravel -> minecraft:sand, a carried crushing recipe at its
        // own 250-tick processing time.
        let mut state = crushing(Some(("minecraft:gravel", 2)));
        let time = crushing_for("minecraft:gravel")
            .expect("gravel is carried")
            .time;
        assert_eq!(time, 250, "the jar's gravel processing_time");
        for tick in 1..time {
            assert!(
                tick_crushing_wheel(&mut state, true),
                "tick {tick} advanced"
            );
        }
        assert_eq!(state.progress, i64::from(time) - 1);
        assert_eq!(state.input, Some(("minecraft:gravel".into(), 2)));
        assert_eq!(state.outputs, [None]);
        assert!(tick_crushing_wheel(&mut state, true));
        assert_eq!(state.progress, 0, "a finished cycle restarts");
        assert_eq!(state.input, Some(("minecraft:gravel".into(), 1)));
        assert_eq!(state.outputs[0], Some(("minecraft:sand".into(), 1)));
    }

    #[test]
    fn the_crushing_table_carries_concrete_vanilla_recipes() {
        let gravel = crushing_for("minecraft:gravel").expect("gravel is carried");
        assert_eq!(gravel.outputs, &[("minecraft:sand", 1)]);
        assert_eq!(gravel.time, 250);
        let blaze = crushing_for("minecraft:blaze_rod").expect("blaze rod is carried");
        assert_eq!(blaze.outputs, &[("minecraft:blaze_powder", 3)]);
        assert_eq!(blaze.time, 100);
        let amethyst_input = "minecraft:amethyst_block";
        let amethyst = crushing_for(amethyst_input).expect("amethyst block is carried");
        assert_eq!(amethyst.outputs, &[("minecraft:amethyst_shard", 3)]);
        assert_eq!(amethyst.time, 150);
    }

    #[test]
    fn the_crushing_table_carries_no_unknown_input() {
        assert_eq!(crushing_for("minecraft:stone"), None);
        assert_eq!(crushing_for("create_reborn:andesite_alloy"), None);
    }

    #[test]
    fn the_crushing_table_is_sorted_unique_and_fits_the_outputs() {
        assert!(!CRUSHING.is_empty(), "the crushing table is carried");
        for pair in CRUSHING.windows(2) {
            assert!(
                pair[0].input < pair[1].input,
                "{} should sort before {}",
                pair[0].input,
                pair[1].input
            );
        }
        for recipe in CRUSHING {
            assert!(!recipe.outputs.is_empty(), "{} has no output", recipe.input);
            assert!(recipe.time > 0, "{} has no processing time", recipe.input);
            assert!(
                recipe.outputs.len() <= CRUSHING_OUTPUT_SLOTS,
                "{} has more distinct outputs than the crushing wheel has slots",
                recipe.input
            );
        }
    }

    #[test]
    fn a_stopped_crushing_wheel_does_not_crush() {
        let mut state = crushing(Some(("minecraft:gravel", 2)));
        for _ in 0..60 {
            assert!(!tick_crushing_wheel(&mut state, false));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.outputs, [None]);
    }

    #[test]
    fn a_crushing_wheel_without_input_does_nothing() {
        let mut state = CrushingWheelState::default();
        assert!(!tick_crushing_wheel(&mut state, true));
        assert_eq!(state, CrushingWheelState::default());
    }

    #[test]
    fn an_input_without_a_crushing_recipe_does_not_crush() {
        let mut state = crushing(Some(("minecraft:stone", 1)));
        assert!(!tick_crushing_wheel(&mut state, true));
        assert_eq!(state.progress, 0);
    }

    #[test]
    fn a_full_crushing_output_holds_the_progress() {
        let mut state = CrushingWheelState {
            outputs: [Some(("minecraft:sand".into(), 64))],
            ..crushing(Some(("minecraft:gravel", 1)))
        };
        for _ in 0..60 {
            assert!(!tick_crushing_wheel(&mut state, true));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.input, Some(("minecraft:gravel".into(), 1)));
    }

    #[test]
    fn a_crushing_wheel_reads_rotation_from_a_shaft_and_drives_nothing() {
        // motor (axis x) -> shaft -> crushing wheel; a shaft coaxially past it
        // is not driven: the crushing wheel is a terminal (it crushes, it
        // does not turn).
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::CrushingWheel,
                axis: Axis::X,
            },
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }

    fn basin(inputs: &[(&str, u32)]) -> BasinState {
        let mut state = BasinState::default();
        for (index, (id, count)) in inputs.iter().enumerate() {
            state.inputs[index] = Some(((*id).to_owned(), *count));
        }
        state
    }

    #[test]
    fn a_basin_mixes_two_items_after_the_mixing_time() {
        // andesite + iron_nugget -> andesite alloy: the jar's andesite_alloy
        // mixing recipe with its c:nuggets/iron tag as iron_nugget.
        let mut state = basin(&[("minecraft:andesite", 2), ("minecraft:iron_nugget", 1)]);
        for tick in 1..MIXING_TIME {
            assert!(
                tick_basin(&mut state, true, HeatLevel::None),
                "tick {tick} advanced"
            );
        }
        assert_eq!(state.progress, i64::from(MIXING_TIME) - 1);
        assert_eq!(state.outputs, [None]);
        assert!(tick_basin(&mut state, true, HeatLevel::None));
        assert_eq!(state.progress, 0, "a finished cycle restarts");
        assert_eq!(state.inputs[0], Some(("minecraft:andesite".into(), 1)));
        assert_eq!(state.inputs[1], None, "the nugget was consumed");
        assert_eq!(
            state.outputs[0],
            Some(("create_reborn:andesite_alloy".into(), 1))
        );
    }

    #[test]
    fn a_basin_recipe_matches_whatever_the_slot_order() {
        // The same two items in the opposite slots mix the same recipe: the
        // match is a multiset, not a slot-by-slot comparison.
        let mut state = basin(&[("minecraft:iron_nugget", 1), ("minecraft:andesite", 1)]);
        for _ in 0..MIXING_TIME {
            assert!(tick_basin(&mut state, true, HeatLevel::None));
        }
        assert_eq!(state.inputs, [None, None, None, None]);
        assert_eq!(
            state.outputs[0],
            Some(("create_reborn:andesite_alloy".into(), 1))
        );
    }

    #[test]
    fn a_basin_needs_every_ingredient() {
        // Andesite alone satisfies no carried recipe: no progress.
        let mut state = basin(&[("minecraft:andesite", 4)]);
        for _ in 0..60 {
            assert!(!tick_basin(&mut state, true, HeatLevel::None));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.outputs, [None]);
    }

    #[test]
    fn a_basin_mixes_dirt_and_water_into_mud() {
        // mud_by_mixing: dirt (the convertable_to_mud tag's vanilla member) +
        // 250 mB water -> mud.
        let mut state = BasinState {
            tank: Some(("minecraft:water".to_owned(), 1000)),
            ..basin(&[("minecraft:dirt", 1)])
        };
        for tick in 1..MIXING_TIME {
            assert!(
                tick_basin(&mut state, true, HeatLevel::None),
                "tick {tick} advanced"
            );
        }
        assert!(tick_basin(&mut state, true, HeatLevel::None));
        assert_eq!(state.inputs, [None, None, None, None]);
        assert_eq!(state.outputs[0], Some(("minecraft:mud".to_owned(), 1)));
        assert_eq!(
            state.tank,
            Some(("minecraft:water".to_owned(), 750)),
            "the recipe drank 250 mB"
        );
    }

    #[test]
    fn a_basin_mud_needs_the_water_amount() {
        let mut state = BasinState {
            tank: Some(("minecraft:water".to_owned(), 249)),
            ..basin(&[("minecraft:dirt", 1)])
        };
        for _ in 0..60 {
            assert!(
                !tick_basin(&mut state, true, HeatLevel::None),
                "249 mB is short of the recipe's 250"
            );
        }
        state.tank = Some(("minecraft:water".to_owned(), 250));
        for _ in 0..MIXING_TIME {
            tick_basin(&mut state, true, HeatLevel::None);
        }
        assert_eq!(state.outputs[0], Some(("minecraft:mud".to_owned(), 1)));
        assert_eq!(state.tank, None, "the whole measure was consumed");
    }

    #[test]
    fn the_basin_tank_takes_one_bucket_and_gives_it_back() {
        let mut tank = None;
        assert_eq!(tank_insert(&mut tank, "minecraft:water", 1000), 1000);
        assert_eq!(tank, Some(("minecraft:water".to_owned(), 1000)));
        assert_eq!(
            tank_insert(&mut tank, "minecraft:water", 500),
            0,
            "the tank is full"
        );
        assert_eq!(
            tank_insert(&mut tank, "minecraft:lava", 1000),
            0,
            "one fluid at a time"
        );
        assert_eq!(
            tank_extract(&mut tank, 1000),
            Some(("minecraft:water".to_owned(), 1000))
        );
        assert_eq!(tank, None);
    }

    #[test]
    fn a_stopped_basin_does_not_mix() {
        let mut state = basin(&[("minecraft:andesite", 1), ("minecraft:iron_nugget", 1)]);
        for _ in 0..60 {
            assert!(!tick_basin(&mut state, false, HeatLevel::None));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.outputs, [None]);
    }

    #[test]
    fn a_basin_without_input_does_nothing() {
        let mut state = BasinState::default();
        assert!(!tick_basin(&mut state, true, HeatLevel::None));
        assert_eq!(state, BasinState::default());
    }

    #[test]
    fn a_full_basin_output_holds_the_progress() {
        let mut state = BasinState {
            outputs: [Some(("create_reborn:andesite_alloy".into(), 64))],
            ..basin(&[("minecraft:andesite", 1), ("minecraft:iron_nugget", 1)])
        };
        for _ in 0..60 {
            assert!(!tick_basin(&mut state, true, HeatLevel::None));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.inputs[0], Some(("minecraft:andesite".into(), 1)));
    }

    #[test]
    fn the_mixing_table_carries_the_concrete_item_recipes() {
        let inputs = [
            Some(("minecraft:andesite".to_owned(), 1)),
            Some(("minecraft:iron_nugget".to_owned(), 1)),
        ];
        let alloy = mixing_for(&inputs, None).expect("andesite + iron nugget is carried");
        assert_eq!(
            alloy.ingredients,
            &["minecraft:andesite", "minecraft:iron_nugget"]
        );
        assert_eq!(alloy.outputs, &[("create_reborn:andesite_alloy", 1)]);
    }

    #[test]
    fn the_mixing_table_carries_the_mud_recipe() {
        // mud_by_mixing: the convertable_to_mud block tag's vanilla dirt
        // member + 250 mB water -> mud.
        let inputs = [Some(("minecraft:dirt".to_owned(), 1))];
        let water = ("minecraft:water".to_owned(), 250);
        let mud = mixing_for(&inputs, Some(&water)).expect("dirt + water is carried");
        assert_eq!(mud.ingredients, &["minecraft:dirt"]);
        assert_eq!(mud.fluid, Some(("minecraft:water", 250)));
        assert_eq!(mud.outputs, &[("minecraft:mud", 1)]);
        assert_eq!(
            mixing_for(&inputs, None),
            None,
            "the mud recipe needs water"
        );
    }

    #[test]
    fn a_heated_recipe_needs_heat() {
        // lava_from_cobble: cobblestone -> 50 mB lava, heated. Without heat
        // nothing advances; with heat one mixing cycle melts it.
        let mut state = basin(&[("minecraft:cobblestone", 1)]);
        for _ in 0..60 {
            let melted = tick_basin(&mut state, true, HeatLevel::None);
            assert!(!melted, "no heat, no melting");
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.inputs[0], Some(("minecraft:cobblestone".into(), 1)));
        for tick in 1..MIXING_TIME {
            assert!(
                tick_basin(&mut state, true, HeatLevel::Superheated),
                "tick {tick} advanced"
            );
        }
        assert!(tick_basin(&mut state, true, HeatLevel::Superheated));
        assert_eq!(state.inputs, [None, None, None, None]);
        assert_eq!(state.tank, Some(("minecraft:lava".to_owned(), 50)));
    }

    #[test]
    fn the_mixing_table_carries_the_heat_recipe() {
        // lava_from_cobble: the c:cobblestones tag's cobblestone member ->
        // 50 mB lava in the tank, with the jar's heat requirement.
        let inputs = [Some(("minecraft:cobblestone".to_owned(), 1))];
        let lava = mixing_for(&inputs, None).expect("cobblestone is carried");
        assert_eq!(
            lava.heat,
            HeatLevel::Superheated,
            "the lava row asks for superheated heat"
        );
        assert_eq!(lava.fluid_output, Some(("minecraft:lava", 50)));
        assert_eq!(lava.outputs, &[]);
    }

    #[test]
    fn a_heated_recipe_fills_the_tank_but_not_past_its_capacity() {
        let mut state = BasinState {
            tank: Some(("minecraft:lava".to_owned(), 950)),
            ..basin(&[("minecraft:cobblestone", 1)])
        };
        for _ in 0..MIXING_TIME {
            tick_basin(&mut state, true, HeatLevel::Superheated);
        }
        assert_eq!(
            state.tank,
            Some(("minecraft:lava".to_owned(), 1000)),
            "the 50 mB went in"
        );
        state.inputs[0] = Some(("minecraft:cobblestone".to_owned(), 1));
        for _ in 0..60 {
            assert!(
                !tick_basin(&mut state, true, HeatLevel::Superheated),
                "a full tank holds the cycle rather than spilling"
            );
        }
    }

    #[test]
    fn a_heat_source_is_a_hot_block() {
        // The vanilla members of the jar's passive_boiler_heaters tag.
        for id in [
            "minecraft:magma_block",
            "minecraft:lava",
            "minecraft:campfire",
            "minecraft:soul_campfire",
            "minecraft:fire",
            "minecraft:soul_fire",
        ] {
            assert!(is_heat_source(id), "{id} is a heat source");
        }
        for id in ["minecraft:stone", "minecraft:water", "minecraft:air", ""] {
            assert!(!is_heat_source(id), "{id} is not a heat source");
        }
    }

    #[test]
    fn heat_levels_satisfy_their_requirement() {
        assert!(HeatLevel::Heated.satisfies(HeatLevel::Heated));
        assert!(
            !HeatLevel::Heated.satisfies(HeatLevel::Superheated),
            "a heated source is not superheated"
        );
        assert!(
            HeatLevel::Superheated.satisfies(HeatLevel::Heated),
            "hotter satisfies cooler"
        );
        assert!(HeatLevel::Superheated.satisfies(HeatLevel::Superheated));
        assert!(HeatLevel::None.satisfies(HeatLevel::None));
        assert!(!HeatLevel::None.satisfies(HeatLevel::Heated));
    }

    #[test]
    fn a_superheated_recipe_needs_superheated_heat() {
        // lava_from_cobble is superheated: a merely heated source does not run
        // it, a superheated one does.
        let mut state = basin(&[("minecraft:cobblestone", 1)]);
        for _ in 0..MIXING_TIME {
            assert!(!tick_basin(&mut state, true, HeatLevel::Heated));
        }
        assert_eq!(state.inputs[0], Some(("minecraft:cobblestone".into(), 1)));
        for _ in 0..MIXING_TIME {
            tick_basin(&mut state, true, HeatLevel::Superheated);
        }
        assert_eq!(state.inputs, [None, None, None, None]);
        assert_eq!(state.tank, Some(("minecraft:lava".to_owned(), 50)));
    }

    #[test]
    fn a_burner_fuel_is_a_furnace_fuel_or_blaze_cake() {
        assert_eq!(
            burner_fuel("minecraft:coal", Some(1600)),
            Some((BurnerFuel::Regular, 1600))
        );
        assert_eq!(
            burner_fuel(BLAZE_CAKE, None),
            Some((BurnerFuel::Special, BLAZE_CAKE_BURN)),
            "a blaze cake burns its own time"
        );
        assert_eq!(
            burner_fuel("minecraft:stone", None),
            None,
            "stone is no fuel"
        );
        assert_eq!(
            burner_fuel("minecraft:stone", Some(0)),
            None,
            "a zero burn is no fuel"
        );
    }

    #[test]
    fn a_burner_burns_its_fuel_down_and_consumes_a_refill() {
        let mut state = BurnerState::default();
        assert_eq!(state.heat(), HeatLevel::None);
        assert!(
            tick_burner(&mut state, Some((BurnerFuel::Regular, 2))),
            "the slot's fuel is consumed"
        );
        assert_eq!(state.burn, 2);
        assert_eq!(state.fuel, Some(BurnerFuel::Regular));
        assert_eq!(state.heat(), HeatLevel::Heated);
        assert!(
            !tick_burner(&mut state, Some((BurnerFuel::Special, 10))),
            "a burning burner takes no second fuel"
        );
        assert_eq!(state.burn, 1);
        assert!(!tick_burner(&mut state, None));
        assert_eq!(state, BurnerState::default(), "the fuel burned out");
        assert_eq!(state.heat(), HeatLevel::None);
    }

    #[test]
    fn a_burner_heat_follows_its_fuel() {
        let mut state = BurnerState {
            burn: 5,
            fuel: Some(BurnerFuel::Special),
        };
        assert_eq!(state.heat(), HeatLevel::Superheated);
        state.fuel = Some(BurnerFuel::Regular);
        assert_eq!(state.heat(), HeatLevel::Heated);
        state.burn = 0;
        assert_eq!(state.heat(), HeatLevel::None, "nothing burns, no heat");
    }

    #[test]
    fn the_mixing_table_needs_a_concrete_item_per_ingredient() {
        assert_eq!(mixing_for(&[], None), None);
        let single = [Some(("minecraft:andesite".to_owned(), 1))];
        assert_eq!(
            mixing_for(&single, None),
            None,
            "one ingredient is not the pair"
        );
        let wrong_nugget = [
            Some(("minecraft:andesite".to_owned(), 1)),
            Some(("minecraft:gold_nugget".to_owned(), 1)),
        ];
        assert_eq!(
            mixing_for(&wrong_nugget, None),
            None,
            "a different nugget is not the carried ingredient"
        );
    }

    #[test]
    fn the_mixing_table_is_sorted_unique_and_fits_the_slots() {
        assert!(!MIXING.is_empty(), "the mixing table is carried");
        for pair in MIXING.windows(2) {
            assert!(
                (pair[0].ingredients, pair[0].fluid) < (pair[1].ingredients, pair[1].fluid),
                "{:?} should sort before {:?}",
                pair[0].ingredients,
                pair[1].ingredients
            );
        }
        let mut seen = std::collections::HashSet::new();
        for recipe in MIXING {
            assert!(
                !recipe.ingredients.is_empty(),
                "a recipe without ingredients"
            );
            assert!(
                recipe.ingredients.iter().all(|id| !id.is_empty()),
                "an empty ingredient id"
            );
            assert!(
                seen.insert((recipe.ingredients, recipe.fluid)),
                "{recipe:?} is duplicated"
            );
            assert!(
                recipe.ingredients.len() <= BASIN_INPUT_SLOTS,
                "{recipe:?} has more ingredients than the basin has input slots"
            );
            assert!(
                recipe
                    .fluid
                    .is_none_or(|(_, amount)| amount > 0 && amount <= BASIN_TANK_CAPACITY),
                "{recipe:?} asks more fluid than the basin's tank holds"
            );
            assert!(
                !recipe.outputs.is_empty() || recipe.fluid_output.is_some(),
                "{recipe:?} has no output"
            );
            assert!(
                recipe
                    .fluid_output
                    .is_none_or(|(_, amount)| amount > 0 && amount <= BASIN_TANK_CAPACITY),
                "{recipe:?} leaves more fluid than the basin's tank holds"
            );
            assert!(
                recipe.outputs.len() <= BASIN_OUTPUT_SLOTS,
                "{recipe:?} has more distinct outputs than the basin has output slots"
            );
        }
    }

    #[test]
    fn a_mixing_ingredient_is_what_the_basin_click_admits() {
        assert!(is_mixing_ingredient("minecraft:andesite"));
        assert!(is_mixing_ingredient("minecraft:iron_nugget"));
        assert!(!is_mixing_ingredient("minecraft:stone"));
    }

    #[test]
    fn a_compacting_basin_forms_the_product_after_its_time() {
        // 2 flint + calcite + 100 mB lava -> diorite: the jar's
        // diorite_from_flint compacting recipe.
        let mut state = BasinState {
            tank: Some(("minecraft:lava".to_owned(), 1000)),
            ..basin(&[("minecraft:flint", 2), ("minecraft:calcite", 1)])
        };
        for tick in 1..COMPACTING_TIME {
            assert!(
                tick_compacting(&mut state, true, HeatLevel::None),
                "tick {tick} advanced"
            );
        }
        assert_eq!(state.progress, i64::from(COMPACTING_TIME) - 1);
        assert_eq!(state.outputs, [None]);
        assert!(tick_compacting(&mut state, true, HeatLevel::None));
        assert_eq!(state.progress, 0, "a finished cycle restarts");
        assert_eq!(state.inputs, [None, None, None, None]);
        assert_eq!(state.outputs[0], Some(("minecraft:diorite".to_owned(), 1)));
        assert_eq!(
            state.tank,
            Some(("minecraft:lava".to_owned(), 900)),
            "the recipe drank 100 mB"
        );
    }

    #[test]
    fn a_compacting_basin_needs_the_press() {
        let mut state = BasinState {
            tank: Some(("minecraft:lava".to_owned(), 1000)),
            ..basin(&[("minecraft:flint", 2), ("minecraft:calcite", 1)])
        };
        for _ in 0..60 {
            assert!(!tick_compacting(&mut state, false, HeatLevel::None));
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.outputs, [None]);
    }

    #[test]
    fn a_compacting_basin_needs_its_lava() {
        let mut state = basin(&[("minecraft:flint", 2), ("minecraft:calcite", 1)]);
        for _ in 0..60 {
            assert!(
                !tick_compacting(&mut state, true, HeatLevel::None),
                "no lava, no compacting"
            );
        }
        assert_eq!(state.progress, 0);
        assert_eq!(state.outputs, [None]);
    }

    #[test]
    fn the_compacting_table_carries_the_flint_recipes() {
        let inputs = [
            Some(("minecraft:flint".to_owned(), 2)),
            Some(("minecraft:calcite".to_owned(), 1)),
        ];
        let lava = ("minecraft:lava".to_owned(), 100);
        let diorite =
            compacting_for(&inputs, Some(&lava)).expect("2 flint + calcite + lava is carried");
        assert_eq!(
            diorite.ingredients,
            &["minecraft:calcite", "minecraft:flint", "minecraft:flint"]
        );
        assert_eq!(diorite.fluid, Some(("minecraft:lava", 100)));
        assert_eq!(diorite.outputs, &[("minecraft:diorite", 1)]);
        assert_eq!(compacting_for(&inputs, None), None, "the recipe needs lava");
        let few_lava = ("minecraft:lava".to_owned(), 99);
        assert_eq!(
            compacting_for(&inputs, Some(&few_lava)),
            None,
            "99 mB is short of the recipe's 100"
        );
    }

    #[test]
    fn the_compacting_table_is_sorted_unique_and_fits_the_slots() {
        assert!(!COMPACTING.is_empty(), "the compacting table is carried");
        for pair in COMPACTING.windows(2) {
            assert!(
                (pair[0].ingredients, pair[0].fluid) < (pair[1].ingredients, pair[1].fluid),
                "{:?} should sort before {:?}",
                pair[0].ingredients,
                pair[1].ingredients
            );
        }
        let mut seen = std::collections::HashSet::new();
        for recipe in COMPACTING {
            assert!(
                !recipe.ingredients.is_empty(),
                "a recipe without ingredients"
            );
            assert!(
                seen.insert((recipe.ingredients, recipe.fluid)),
                "{recipe:?} is duplicated"
            );
            // A slot holds a stack: what must fit is the distinct ids.
            let distinct: std::collections::HashSet<&&str> = recipe.ingredients.iter().collect();
            assert!(
                distinct.len() <= BASIN_INPUT_SLOTS,
                "{recipe:?} has more distinct ingredients than the basin has input slots"
            );
            assert!(
                recipe
                    .fluid
                    .is_none_or(|(_, amount)| amount > 0 && amount <= BASIN_TANK_CAPACITY),
                "{recipe:?} asks more fluid than the basin's tank holds"
            );
            assert!(!recipe.outputs.is_empty(), "{recipe:?} has no output");
            assert!(
                recipe.outputs.len() <= BASIN_OUTPUT_SLOTS,
                "{recipe:?} has more distinct outputs than the basin has output slots"
            );
        }
    }

    #[test]
    fn a_basin_ingredient_is_what_the_basin_click_admits() {
        assert!(is_basin_ingredient("minecraft:andesite"));
        assert!(is_basin_ingredient("minecraft:flint"));
        assert!(is_basin_ingredient("minecraft:calcite"));
        assert!(!is_basin_ingredient("minecraft:stone"));
    }

    #[test]
    fn a_basin_reads_rotation_from_a_shaft_and_drives_nothing() {
        // motor (axis x) -> shaft -> basin; a shaft coaxially past it is not
        // driven: the basin is a terminal (it mixes, it does not turn).
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::Basin,
                axis: Axis::X,
            },
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }

    #[test]
    fn a_mixer_reads_rotation_from_above_and_drives_nothing() {
        // motor (axis y) -> shaft -> mixer; a shaft coaxially below it is not
        // driven: the mixer is a terminal (it mixes, it does not turn).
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
                kind: Kind::Mixer,
                axis: Axis::Y,
            },
            Node {
                pos: [0, 99, 0],
                kind: Kind::Shaft,
                axis: Axis::Y,
            },
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }

    #[test]
    fn a_mixer_drives_mixing_from_above() {
        assert!(mixing_drive(true, None), "a driven basin mixes");
        assert!(!mixing_drive(false, None), "an undriven basin is idle");
        assert!(mixing_drive(false, Some(true)), "a driven mixer runs it");
        assert!(
            !mixing_drive(false, Some(false)),
            "an idle mixer does nothing"
        );
        assert!(mixing_drive(true, Some(false)), "the basin still mixes");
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

    fn target<'a>(id: &'a str, axis: Axis, speed: &'a str) -> DeployerTarget<'a> {
        DeployerTarget {
            target: (id, axis, speed),
            replaceable: false,
            held_block: None,
            entity: DeployerEntity::None,
        }
    }

    #[test]
    fn a_wrench_toggles_the_deployer_mode() {
        // The wrench click flips the saved mode both ways (jar ponder text_2:
        // a wrench makes the deployer imitate a left-click instead).
        assert_eq!(DeployerMode::Use.toggled(), DeployerMode::Harvest);
        assert_eq!(DeployerMode::Harvest.toggled(), DeployerMode::Use);
        assert_eq!(DeployerMode::Use.toggled().toggled(), DeployerMode::Use);
    }

    #[test]
    fn a_driven_deployer_applies_each_carried_application() {
        // The family rule with exact values: the hand item is applied to the
        // target two cells ahead and one item is consumed; the encasing rules
        // keep the target's axis and speed class.
        let cases = [
            (
                "create_reborn:andesite_casing",
                ("create_reborn:cogwheel", Axis::X, "rev"),
                "create_reborn:andesite_encased_cogwheel[axis=x,bottom_shaft=false,speed=rev,top_shaft=false]",
            ),
            (
                "create_reborn:brass_casing",
                ("create_reborn:large_cogwheel", Axis::Z, "fwd"),
                "create_reborn:brass_encased_large_cogwheel[axis=z,bottom_shaft=false,speed=fwd,top_shaft=false]",
            ),
            (
                "create_reborn:andesite_casing",
                ("create_reborn:shaft", Axis::Y, "fwd"),
                "create_reborn:andesite_encased_shaft[axis=y,speed=fwd]",
            ),
            (
                "create_reborn:andesite_alloy",
                ("minecraft:stripped_oak_log", Axis::Y, "stop"),
                "create_reborn:andesite_casing",
            ),
        ];
        for (hand, (target_id, axis, speed), expected) in cases {
            let mut state = DeployerState {
                hand: Some((hand.to_owned(), 1)),
                ..DeployerState::default()
            };
            let facts = target(target_id, axis, speed);
            let tick = tick_deployer(&mut state, true, false, Some(facts));
            assert_eq!(
                tick,
                DeployerTick::Applied {
                    state: expected.to_owned()
                },
                "applying {hand} to {target_id}"
            );
            assert_eq!(
                state.hand, None,
                "the hand is consumed by {hand} on {target_id}"
            );
            assert_eq!(
                state.cooldown, 20,
                "the cycle restarts after {hand} on {target_id}"
            );
        }
    }

    #[test]
    fn an_unpowered_deployer_keeps_its_hand() {
        let mut state = DeployerState {
            hand: Some(("create_reborn:andesite_casing".to_owned(), 1)),
            ..DeployerState::default()
        };
        let before = state.clone();
        let tick = tick_deployer(
            &mut state,
            false,
            false,
            Some(target("create_reborn:cogwheel", Axis::X, "rev")),
        );
        assert_eq!(tick, DeployerTick::Idle);
        assert_eq!(state, before, "no rotation, no application, no consumption");
    }

    #[test]
    fn a_deployer_without_a_matching_pair_does_nothing() {
        // A block item on a target no rule names is not placed, and a block
        // item never right-clicks the target: nothing is consumed.
        let mut state = DeployerState {
            hand: Some(("create_reborn:andesite_casing".to_owned(), 1)),
            ..DeployerState::default()
        };
        let before = state.clone();
        let tick = tick_deployer(
            &mut state,
            true,
            false,
            Some(DeployerTarget {
                target: ("minecraft:stone", Axis::Y, "stop"),
                replaceable: false,
                held_block: Some("create_reborn:andesite_casing"),
                entity: DeployerEntity::None,
            }),
        );
        assert_eq!(tick, DeployerTick::Idle);
        assert_eq!(state, before, "an unlisted pair consumes nothing");
    }

    #[test]
    fn a_deployer_places_a_block_item_into_a_replaceable_target() {
        // The right-click place rule: a block item fills an air cell, one
        // item is consumed and the cycle restarts.
        let mut state = DeployerState {
            hand: Some(("minecraft:oak_planks".to_owned(), 2)),
            ..DeployerState::default()
        };
        let tick = tick_deployer(
            &mut state,
            true,
            false,
            Some(DeployerTarget {
                target: ("minecraft:air", Axis::Y, "stop"),
                replaceable: true,
                held_block: Some("minecraft:oak_planks"),
                entity: DeployerEntity::None,
            }),
        );
        assert_eq!(
            tick,
            DeployerTick::Applied {
                state: "minecraft:oak_planks".to_owned()
            }
        );
        assert_eq!(
            state.hand,
            Some(("minecraft:oak_planks".to_owned(), 1)),
            "one plank is placed"
        );
        assert_eq!(state.cooldown, DEPLOYER_CYCLE);
    }

    #[test]
    fn a_block_item_on_a_solid_target_is_not_placed() {
        let mut state = DeployerState {
            hand: Some(("minecraft:oak_planks".to_owned(), 2)),
            ..DeployerState::default()
        };
        let before = state.clone();
        let tick = tick_deployer(
            &mut state,
            true,
            false,
            Some(DeployerTarget {
                target: ("minecraft:stone", Axis::Y, "stop"),
                replaceable: false,
                held_block: Some("minecraft:oak_planks"),
                entity: DeployerEntity::None,
            }),
        );
        assert_eq!(tick, DeployerTick::Idle);
        assert_eq!(
            state, before,
            "a block item never right-clicks a solid target"
        );
    }

    #[test]
    fn a_deployer_uses_the_held_item_when_no_rule_applies() {
        // A tool (not a block item) is used on the target: the glue runs the
        // engine's right-click path and keeps the stack.
        let mut state = DeployerState {
            hand: Some(("minecraft:iron_axe".to_owned(), 1)),
            ..DeployerState::default()
        };
        let tick = tick_deployer(
            &mut state,
            true,
            false,
            Some(target("minecraft:oak_log", Axis::Y, "stop")),
        );
        assert_eq!(tick, DeployerTick::Use);
        assert_eq!(state.hand, Some(("minecraft:iron_axe".to_owned(), 1)));
        assert_eq!(state.cooldown, DEPLOYER_CYCLE);
    }

    #[test]
    fn a_redstone_powered_deployer_waits_without_activating() {
        // Upstream's `redstoneLocked` skips `start()`: a powered deployer
        // neither acts nor consumes its hand, but its cycle keeps running
        // (the check sits after the timer, as upstream's does).
        let log = target("minecraft:oak_log", Axis::Y, "stop");
        let mut state = DeployerState {
            hand: Some(("minecraft:iron_axe".to_owned(), 1)),
            ..DeployerState::default()
        };
        let before = state.clone();
        assert_eq!(
            tick_deployer(&mut state, true, true, Some(log)),
            DeployerTick::Idle,
            "a powered deployer does not activate"
        );
        assert_eq!(state, before, "a powered deployer consumes nothing");
        // The unpowered control in the same test: the identical call acts.
        assert_eq!(
            tick_deployer(&mut state, true, false, Some(log)),
            DeployerTick::Use,
            "the unpowered control uses the axe"
        );
        // The cycle is not frozen: a waiting timer still counts down.
        let mut waiting = DeployerState {
            hand: Some(("minecraft:iron_axe".to_owned(), 1)),
            cooldown: 5,
            ..DeployerState::default()
        };
        assert_eq!(
            tick_deployer(&mut waiting, true, true, Some(log)),
            DeployerTick::Idle
        );
        assert_eq!(
            waiting.cooldown, 4,
            "the powered deployer's cycle keeps running"
        );
    }

    #[test]
    fn a_harvest_mode_deployer_breaks_the_target() {
        let mut state = DeployerState {
            hand: Some(("minecraft:iron_pickaxe".to_owned(), 1)),
            mode: DeployerMode::Harvest,
            ..DeployerState::default()
        };
        let tick = tick_deployer(
            &mut state,
            true,
            false,
            Some(target("minecraft:stone", Axis::Y, "stop")),
        );
        assert_eq!(tick, DeployerTick::Harvest);
        assert_eq!(state.hand, Some(("minecraft:iron_pickaxe".to_owned(), 1)));
        assert_eq!(state.cooldown, DEPLOYER_CYCLE);
    }

    #[test]
    fn a_harvest_deployer_attacks_a_mob_in_front() {
        // The left-click's mob half (jar ponder "and Attack Mobs"): a living
        // entity in the target cell is hit before the block behind it, with
        // the held stack and one fixed hit of damage; the stack is kept.
        let mut state = DeployerState {
            hand: Some(("minecraft:iron_sword".to_owned(), 1)),
            mode: DeployerMode::Harvest,
            ..DeployerState::default()
        };
        let facts = DeployerTarget {
            entity: DeployerEntity::Hurtable,
            ..target("minecraft:air", Axis::Y, "stop")
        };
        let tick = tick_deployer(&mut state, true, false, Some(facts));
        assert_eq!(tick, DeployerTick::Attack { damage: 2.0 });
        assert_eq!(
            state.hand,
            Some(("minecraft:iron_sword".to_owned(), 1)),
            "an attack keeps the held stack"
        );
        assert_eq!(state.cooldown, DEPLOYER_CYCLE);
    }

    #[test]
    fn an_invulnerable_mob_is_not_attacked() {
        // The engine refuses a hit during the target's hurt cooldown, so the
        // deployer waits: it neither attacks nor falls through to the block.
        let mut state = DeployerState {
            hand: Some(("minecraft:iron_sword".to_owned(), 1)),
            mode: DeployerMode::Harvest,
            ..DeployerState::default()
        };
        let before = state.clone();
        let facts = DeployerTarget {
            entity: DeployerEntity::Invulnerable,
            ..target("minecraft:air", Axis::Y, "stop")
        };
        assert_eq!(
            tick_deployer(&mut state, true, false, Some(facts)),
            DeployerTick::Idle
        );
        assert_eq!(state, before, "a waiting deployer writes nothing");
    }

    #[test]
    fn a_filtered_deployer_activates_only_with_a_matching_hand() {
        // The jar ponder text_13: "When a filter is set, it activates only
        // while holding a matching item". The non-matching half is the
        // overflow rule, tested below.
        let log = target("minecraft:oak_log", Axis::Y, "stop");
        let mut state = DeployerState {
            hand: Some(("minecraft:iron_axe".to_owned(), 1)),
            filter: Some("minecraft:iron_axe".to_owned()),
            ..DeployerState::default()
        };
        assert_eq!(
            tick_deployer(&mut state, true, false, Some(log)),
            DeployerTick::Use,
            "a hand matching the filter is used"
        );
    }

    #[test]
    fn a_filtered_deployer_ejects_a_non_matching_hand_into_its_overflow() {
        // The jar hint "full_deployer": excess items wait in the deployer's
        // overflow and must be extracted. Upstream moves a non-matching hand
        // stack into `overflowItems` and does not activate while it is full;
        // this port keeps one overflow slot.
        let log = target("minecraft:oak_log", Axis::Y, "stop");
        let mut state = DeployerState {
            hand: Some(("minecraft:oak_planks".to_owned(), 1)),
            filter: Some("minecraft:iron_axe".to_owned()),
            ..DeployerState::default()
        };
        let _ = tick_deployer(&mut state, true, false, Some(log));
        assert_eq!(
            state.hand, None,
            "the non-matching hand moves into the overflow"
        );
        // The overflow now holds the ejected stack: even a matching hand waits.
        state.hand = Some(("minecraft:iron_axe".to_owned(), 1));
        state.filter = Some("minecraft:iron_axe".to_owned());
        let before = state.clone();
        assert_eq!(
            tick_deployer(&mut state, true, false, Some(log)),
            DeployerTick::Idle,
            "a deployer with a full overflow does not activate"
        );
        assert_eq!(state, before, "a waiting deployer writes nothing");
    }

    #[test]
    fn a_filtered_deployer_refuses_extracting_a_matching_item() {
        // The jar ponder text_15: "...and only non-matching items will be
        // extracted". Upstream refuses the extraction of a stack matching the
        // filter and lets every other item out; no filter lets anything out.
        assert!(
            deployer_extract_refused(Some("minecraft:iron_axe"), "minecraft:iron_axe"),
            "a matching item is not extracted"
        );
        assert!(
            !deployer_extract_refused(Some("minecraft:iron_axe"), "minecraft:oak_planks"),
            "a non-matching item is extracted"
        );
        assert!(
            !deployer_extract_refused(None, "minecraft:iron_axe"),
            "an unfiltered deployer extracts anything"
        );
    }

    #[test]
    fn a_driven_drill_breaks_the_block_it_faces_after_its_time() {
        let mut state = DrillState::default();
        for tick in 1..DRILL_TIME {
            assert_eq!(
                tick_drill(&mut state, true, Some("minecraft:stone")),
                DrillTick::Working,
                "tick {tick} advanced"
            );
        }
        assert_eq!(state.progress, i64::from(DRILL_TIME) - 1);
        assert_eq!(
            tick_drill(&mut state, true, Some("minecraft:stone")),
            DrillTick::Break
        );
        assert_eq!(state.progress, 0, "a finished block restarts the next one");
        assert_eq!(state.target.as_deref(), Some("minecraft:stone"));
    }

    #[test]
    fn an_undriven_drill_leaves_its_target() {
        let mut state = DrillState::default();
        for _ in 0..120 {
            assert_eq!(
                tick_drill(&mut state, false, Some("minecraft:stone")),
                DrillTick::Idle
            );
        }
        assert_eq!(
            state.progress, 0,
            "an undriven drill never breaks its block"
        );
    }

    #[test]
    fn a_drill_restarts_on_a_changed_target() {
        let mut state = DrillState::default();
        for _ in 0..30 {
            tick_drill(&mut state, true, Some("minecraft:stone"));
        }
        assert_eq!(state.progress, 30);
        assert_eq!(
            tick_drill(&mut state, true, Some("minecraft:dirt")),
            DrillTick::Working
        );
        assert_eq!(state.progress, 1, "a new target starts from zero");
        assert_eq!(state.target.as_deref(), Some("minecraft:dirt"));
    }

    #[test]
    fn a_drill_without_a_target_does_nothing() {
        let mut state = DrillState::default();
        for _ in 0..120 {
            assert_eq!(tick_drill(&mut state, true, None), DrillTick::Idle);
        }
        assert_eq!(state, DrillState::default(), "air is not a target");
    }

    #[test]
    fn a_drill_collects_its_drops_and_reports_what_does_not_fit() {
        let mut outputs = <[Option<(String, u32)>; DRILL_OUTPUT_SLOTS]>::default();
        let first = drill_add(&mut outputs, &[("minecraft:cobblestone".to_owned(), 1)]);
        assert!(first.is_empty(), "one cobblestone fits");
        let slot = outputs[0].clone();
        assert_eq!(slot, Some(("minecraft:cobblestone".to_owned(), 1)));
        // A second batch of the same item merges into the same slot.
        let second = drill_add(&mut outputs, &[("minecraft:cobblestone".to_owned(), 2)]);
        assert!(second.is_empty(), "a second batch fits");
        let slot = outputs[0].clone();
        assert_eq!(slot, Some(("minecraft:cobblestone".to_owned(), 3)));
        // Fill the remaining slots, then the overflow comes back, never lost.
        let fill: Vec<(String, u32)> = (0..DRILL_OUTPUT_SLOTS - 1)
            .map(|i| (format!("minecraft:item_{i}"), 64))
            .collect();
        assert!(drill_add(&mut outputs, &fill).is_empty());
        let left = drill_add(&mut outputs, &[("minecraft:extra".to_owned(), 5)]);
        assert_eq!(left, vec![("minecraft:extra".to_owned(), 5)]);
    }

    #[test]
    fn a_drill_reads_rotation_from_a_shaft_and_drives_nothing() {
        // motor (axis x) -> shaft -> drill; a shaft coaxially past the drill
        // is not driven: the drill breaks blocks, it does not turn.
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::Drill,
                axis: Axis::X,
            },
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }

    #[test]
    fn a_depot_insert_fills_an_empty_slot() {
        let mut slot: DepotSlot = None;
        let offer = ("minecraft:andesite".to_owned(), 3);
        assert_eq!(depot_insert(&mut slot, Some(&offer), 64), None);
        assert_eq!(slot, Some(offer));
    }

    #[test]
    fn a_depot_merges_the_same_item_up_to_the_stack_limit() {
        let mut slot: DepotSlot = Some(("minecraft:andesite".to_owned(), 60));
        let offer = ("minecraft:andesite".to_owned(), 10);
        assert_eq!(
            depot_insert(&mut slot, Some(&offer), 64),
            Some(("minecraft:andesite".to_owned(), 6))
        );
        assert_eq!(slot, Some(("minecraft:andesite".to_owned(), 64)));
    }

    #[test]
    fn a_depot_refuses_a_different_item_without_changing_its_slot() {
        let mut slot: DepotSlot = Some(("minecraft:andesite".to_owned(), 2));
        let offer = ("minecraft:stone".to_owned(), 1);
        assert_eq!(depot_insert(&mut slot, Some(&offer), 64), Some(offer));
        assert_eq!(slot, Some(("minecraft:andesite".to_owned(), 2)));
    }

    #[test]
    fn an_empty_hand_takes_the_depot_stack_once() {
        let mut slot: DepotSlot = Some(("minecraft:andesite".to_owned(), 4));
        assert_eq!(
            depot_take(&mut slot),
            Some(("minecraft:andesite".to_owned(), 4))
        );
        assert_eq!(slot, None);
        assert_eq!(depot_take(&mut slot), None);
    }

    #[test]
    fn a_weighted_ejector_charges_only_while_driven_and_fires_once_per_charge() {
        let mut state = WeightedEjectorState::default();
        // Rotational force with no item builds the charge but never fires,
        // and the charge caps at EJECTOR_CHARGE_TICKS.
        for _ in 0..(EJECTOR_CHARGE_TICKS + 10) {
            assert_eq!(
                tick_weighted_ejector(&mut state, true, false),
                EjectorTick::Charging
            );
        }
        assert_eq!(state.charge, EJECTOR_CHARGE_TICKS);
        // An item on a charged ejector triggers one launch.
        assert_eq!(
            tick_weighted_ejector(&mut state, true, true),
            EjectorTick::Eject
        );
        assert_eq!(state.charge, 0);
        assert_eq!(state.cooldown, EJECTOR_COOLDOWN_TICKS);
        // The cooldown gates another launch even with an item still held.
        for _ in 0..EJECTOR_COOLDOWN_TICKS {
            assert_eq!(
                tick_weighted_ejector(&mut state, true, true),
                EjectorTick::Idle
            );
        }
        // After the cooldown it charges again and can fire a second stack.
        for _ in 0..(EJECTOR_CHARGE_TICKS - 1) {
            assert_eq!(
                tick_weighted_ejector(&mut state, true, true),
                EjectorTick::Charging
            );
        }
        assert_eq!(
            tick_weighted_ejector(&mut state, true, true),
            EjectorTick::Eject
        );
    }

    #[test]
    fn an_undriven_weighted_ejector_loses_its_charge_and_never_fires() {
        let mut state = WeightedEjectorState {
            charge: EJECTOR_CHARGE_TICKS,
            cooldown: 3,
        };
        for _ in 0..(EJECTOR_CHARGE_TICKS * 2) {
            assert_eq!(
                tick_weighted_ejector(&mut state, false, true),
                EjectorTick::Idle
            );
        }
        assert_eq!(
            state,
            WeightedEjectorState::default(),
            "without rotational force the charge and cooldown drain back to rest"
        );
    }

    #[test]
    fn a_weighted_ejector_reads_rotation_from_a_shaft_and_drives_nothing() {
        let nodes = [
            motor(Axis::X),
            shaft(1, Axis::X),
            Node {
                pos: [2, 100, 0],
                kind: Kind::WeightedEjector,
                axis: Axis::X,
            },
            shaft(3, Axis::X),
        ];
        assert_eq!(solve(&nodes), [MOTOR_RPM, MOTOR_RPM, MOTOR_RPM, 0]);
    }
}
