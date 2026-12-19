//! The millstone: the port's first machine.
//!
//! One block entity owns the input/output slots and grinds while the kinetic
//! solver drives the block; the block's container is what automation reaches,
//! and the global right-click hook inserts and takes items. The rules are in
//! [`crate::runtime`] (pure, unit-tested); this module is the machine surface.
use mod_api::BlockEntityEvent;
use mod_api::BlockEntityPart;
use mod_api::BlockEntityRef;
use mod_api::BlockEntityTickEvent;
use mod_api::BlockEntityTickReply;
use mod_api::BlockEntityTicksEvent;
use mod_api::BlockPart;
use mod_api::Compound;
use mod_api::Host;
use mod_api::HostTransaction;
use mod_api::Identifier;
use mod_api::ItemEntityRef;
use mod_api::ItemPlace;
use mod_api::ItemResource;
use mod_api::ItemStack;
use mod_api::LevelRef;
use mod_api::LevelSide;
use mod_api::ModContainer;
use mod_api::Registrar;
use mod_api::RegistrationContext;
use mod_api::RightClickBlockEvent;
use mod_api::ServerHost;
use mod_api::Tag;

use crate::runtime;
use crate::runtime::MillstoneState;

/// The millstone's slots: one input, then the output slots.
const MILLSTONE_INPUT: usize = 0;
/// The millstone's block entity slot count (input + the runtime's outputs).
const MILLSTONE_SLOTS: usize = 1 + runtime::MILLSTONE_OUTPUT_SLOTS;
/// The saved progress key, in the block entity's own compound.
const MILLSTONE_PROGRESS: &str = "Progress";

/// Declares the block entity type and container of `create_reborn:millstone`
/// and attaches the part. The declaration owns the type id and the game
/// creates the entity for the block it is held by.
pub fn register(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::MILLSTONE);
    r.block_container(&block, container());
    let kind = r
        .block_entity_type("millstone")
        .blocks(&["millstone"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, MillstonePart) {
        context.refuse(&format!(
            "create_reborn: the millstone block entity part was refused: {error}"
        ));
    }
}

/// The millstone's container: slot 0 is the input (automation may insert), the
/// rest are outputs (automation may take). No menu: upstream has no millstone
/// GUI, and every face reaches every slot.
fn container() -> ModContainer {
    let all: Vec<usize> = (0..MILLSTONE_SLOTS).collect();
    ModContainer {
        slots: MILLSTONE_SLOTS,
        faces: std::array::from_fn(|_| all.clone()),
        inputs: vec![MILLSTONE_INPUT],
        outputs: (1..MILLSTONE_SLOTS).collect(),
        menu: None,
    }
}

/// A plain-data stack (item id, count) as the live stack, resolved by id.
fn stack_of(entry: Option<&(String, u32)>, host: &mut dyn ServerHost) -> Option<ItemStack> {
    let (id, count) = entry?;
    let id = Identifier::parse(id).ok()?;
    let key = host.item_key(&id)?;
    ItemStack::new(key, *count)
}

/// A live stack as plain data (the runtime takes no mod_api types).
fn entry_of(stack: &ItemStack, host: &dyn Host) -> (String, u32) {
    (stack.item().id(host), stack.count())
}

/// The millstone's saved state: progress from the compound, the stacks from
/// the slots.
fn read_state(items: &[Option<ItemStack>], saved: &Tag, host: &dyn Host) -> MillstoneState {
    let mut state = MillstoneState::default();
    if let Some(Tag::Int(progress)) = saved.get(MILLSTONE_PROGRESS) {
        state.progress = i64::from(*progress);
    }
    state.input = items
        .get(MILLSTONE_INPUT)
        .and_then(Option::as_ref)
        .map(|stack| entry_of(stack, host));
    for (index, slot) in state.outputs.iter_mut().enumerate() {
        *slot = items
            .get(MILLSTONE_INPUT + 1 + index)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, host));
    }
    state
}

/// Writes the solved state back: the slots as stacks, the progress as an int.
fn write_state(
    host: &mut dyn ServerHost,
    items: &mut [Option<ItemStack>],
    saved: &mut Tag,
    state: &MillstoneState,
) {
    if let Some(slot) = items.get_mut(MILLSTONE_INPUT) {
        *slot = stack_of(state.input.as_ref(), host);
    }
    for (index, entry) in state.outputs.iter().enumerate() {
        if let Some(slot) = items.get_mut(MILLSTONE_INPUT + 1 + index) {
            *slot = stack_of(entry.as_ref(), host);
        }
    }
    if let Tag::Compound(map) = saved {
        map.insert(MILLSTONE_PROGRESS.into(), Tag::Int(state.progress as i32));
    }
}

/// A right click on the millstone, in one transaction so a refused half moves
/// nothing: a held millable item goes into the input slot (as much as fits),
/// an empty hand hands every output to the player (`/give` semantics).
pub fn click(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    let Some(entity) = host.block_entity(level, pos) else {
        return false;
    };
    let click = &event.click;
    let Some(held) = click.stack.filter(|stack| stack.count() > 0) else {
        return take_output(host, entity, event);
    };
    let id = held.item().id(&*host);
    if runtime::milling_for(&id).is_none() {
        return false;
    }
    let hand = ItemPlace::PlayerHand {
        player: click.player,
        hand: click.hand,
    };
    host.transaction(|host, tx| -> Result<bool, ()> {
        let current = entity
            .item_slot(&*host, MILLSTONE_INPUT as u32)
            .map_err(|_| ())?;
        let limit = host.max_stack_size(held.item()).unwrap_or(64).min(64);
        let room = match &current {
            None => limit,
            Some(stack) if stack.same_item(held) => limit.saturating_sub(stack.count()),
            Some(_) => 0,
        };
        let count = held.count().min(room);
        if count == 0 {
            return Ok(false);
        }
        let after = match current {
            None => {
                let mut stack = (*held).clone();
                stack.set_count(count).map_err(|_| ())?;
                stack
            }
            Some(mut stack) => {
                let merged = stack.count() + count;
                stack.set_count(merged).map_err(|_| ())?;
                stack
            }
        };
        let taken = hand.extract(&mut *host, tx, &ItemResource::of(held), count);
        if taken != count {
            return Err(());
        }
        let slot = MILLSTONE_INPUT as u32;
        entity
            .set_item_slot(&mut *host, tx, slot, Some(after))
            .map_err(|_| ())?;
        let _ = entity.set_changed(&mut *host);
        Ok(true)
    })
    .unwrap_or(false)
}

/// Takes every output slot into the player's inventory, one transaction: a
/// refused give leaves the slot in place.
fn take_output(
    host: &mut dyn ServerHost,
    entity: BlockEntityRef,
    event: &RightClickBlockEvent<'_>,
) -> bool {
    host.transaction(|host, tx| -> Result<bool, ()> {
        let Some(player) = host.player(event.click.player) else {
            return Ok(false);
        };
        let mut taken = false;
        for slot in 1..MILLSTONE_SLOTS as u32 {
            let Ok(Some(stack)) = entity.item_slot(&*host, slot) else {
                continue;
            };
            player.give_stack(host, stack).map_err(|_| ())?;
            entity
                .set_item_slot(&mut *host, tx, slot, None)
                .map_err(|_| ())?;
            taken = true;
        }
        Ok(taken)
    })
    .unwrap_or(false)
}

/// The millstone block entity: it owns the input/output slots and grinds
/// while the solver drives it.
struct MillstonePart;

#[mod_api::horizon_part]
impl BlockPart for MillstonePart {}

#[mod_api::horizon_part]
impl BlockEntityPart for MillstonePart {
    /// The block's template carries no vanilla block entity, so this
    /// declaration is what makes the game create ours (an empty compound).
    fn block_entity(
        &self,
        _level: LevelSide,
        _event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        Some(Compound::new())
    }

    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.items.len() != MILLSTONE_SLOTS {
            event.entity.items.resize(MILLSTONE_SLOTS, None);
        }
        let pos = event.pos;
        let rotating = match host.level(host.dimension()) {
            Some(level) => crate::rotating_at(&*host, level, pos),
            None => false,
        };
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let changed = {
            let mut state = read_state(&event.entity.items, &saved, &*host);
            let changed = runtime::tick_millstone(&mut state, rotating);
            if changed {
                write_state(host, &mut event.entity.items, &mut saved, &state);
            }
            changed
        };
        if let Tag::Compound(nbt) = saved {
            event.entity.nbt = nbt;
        }
        if !changed {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }
}

/// The fan's saved progress key, in the block entity's own compound.
const FAN_PROGRESS: &str = "Progress";
/// The fan's saved target key: the uuid text of the item entity in progress.
const FAN_TARGET: &str = "Target";

/// Declares the block entity type of `create_reborn:encased_fan` and attaches
/// the part. The fan stores nothing in item slots, so it declares no
/// container: its compound carries the processing progress and target.
pub fn register_fan(r: &mut dyn Registrar, context: &RegistrationContext) {
    let kind = r
        .block_entity_type("encased_fan")
        .blocks(&["encased_fan"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, FanPart) {
        context.refuse(&format!(
            "create_reborn: the encased fan block entity part was refused: {error}"
        ));
    }
}

/// The unit step a `facing` property points along.
fn facing_step(facing: &str) -> Option<[i32; 3]> {
    match facing {
        "east" => Some([1, 0, 0]),
        "west" => Some([-1, 0, 0]),
        "up" => Some([0, 1, 0]),
        "down" => Some([0, -1, 0]),
        "south" => Some([0, 0, 1]),
        "north" => Some([0, 0, -1]),
        _ => None,
    }
}

/// The `facing` property of a block-state string ("" when absent).
fn facing_of(text: &str) -> &str {
    let (_, props) = text.split_once('[').unwrap_or((text, ""));
    let props = props.strip_suffix(']').unwrap_or(props);
    props
        .split(',')
        .find_map(|pair| {
            pair.split_once('=')
                .filter(|(key, _)| *key == "facing")
                .map(|(_, value)| value)
        })
        .unwrap_or("")
}

/// The airflow query box: the fan's axis column, [`runtime::FAN_RANGE`] cells
/// long from its front face. The cross-section is three blocks wide and tall
/// around the fan's cell (a port approximation: upstream's air stream has its
/// own shape, and a dropped item drifts as it settles).
fn airflow_box(pos: [i32; 3], step: [i32; 3]) -> ([f64; 3], [f64; 3]) {
    let mut lo = [
        f64::from(pos[0]) - 1.0,
        f64::from(pos[1]) - 1.0,
        f64::from(pos[2]) - 1.0,
    ];
    let mut hi = [lo[0] + 3.0, lo[1] + 3.0, lo[2] + 3.0];
    let range = f64::from(runtime::FAN_RANGE);
    if step[0] > 0 {
        lo[0] = f64::from(pos[0]) + 1.0;
        hi[0] = lo[0] + range;
    } else if step[0] < 0 {
        lo[0] = f64::from(pos[0]) - range;
        hi[0] = f64::from(pos[0]);
    }
    if step[1] > 0 {
        lo[1] = f64::from(pos[1]) + 1.0;
        hi[1] = lo[1] + range;
    } else if step[1] < 0 {
        lo[1] = f64::from(pos[1]) - range;
        hi[1] = f64::from(pos[1]);
    }
    if step[2] > 0 {
        lo[2] = f64::from(pos[2]) + 1.0;
        hi[2] = lo[2] + range;
    } else if step[2] < 0 {
        lo[2] = f64::from(pos[2]) - range;
        hi[2] = f64::from(pos[2]);
    }
    (lo, hi)
}

/// The airflow cell an entity at `position` sits in: 1 is the cell right in
/// front of the fan, 0 or less is beside or behind it.
fn airflow_index(position: [f64; 3], pos: [i32; 3], step: [i32; 3]) -> i32 {
    let along = (position[0] - (f64::from(pos[0]) + 0.5)) * f64::from(step[0])
        + (position[1] - (f64::from(pos[1]) + 0.5)) * f64::from(step[1])
        + (position[2] - (f64::from(pos[2]) + 0.5)) * f64::from(step[2]);
    (along + 0.5).floor() as i32
}

/// Applies one finished fan recipe to the target item entity: one input item
/// is consumed and the guaranteed outputs are emitted. The last input item's
/// entity carries the first output in place; every other output spawns as an
/// item entity at the same position. A refused stack write changes nothing
/// (the cycle retries), so an output is never duplicated.
fn apply_fan_recipe(
    host: &mut dyn ServerHost,
    level: LevelRef,
    item: ItemEntityRef,
    position: [f64; 3],
    recipe: &runtime::FanRecipe,
) {
    let Some(stack) = item.stack(&*host) else {
        return;
    };
    let count = stack.count();
    let mut emitted = 0_usize;
    if count == 1 {
        let Some((id, n)) = recipe.outputs.first() else {
            return;
        };
        let entry = ((*id).to_owned(), *n);
        let Some(out) = stack_of(Some(&entry), host) else {
            return;
        };
        if !matches!(item.set_stack(host, out), Ok(true)) {
            return;
        }
        emitted = 1;
    } else {
        let mut left = stack.clone();
        if left.set_count(count - 1).is_err() {
            return;
        }
        if !matches!(item.set_stack(host, left), Ok(true)) {
            return;
        }
    }
    for (id, n) in recipe.outputs.iter().skip(emitted) {
        let entry = ((*id).to_owned(), *n);
        let Some(out) = stack_of(Some(&entry), host) else {
            continue;
        };
        let _ = level.spawn_item(host, position[0], position[1], position[2], out, 10);
    }
}

/// The fan block entity: while the solver drives it, it pushes the entities
/// in its airflow and processes the nearest item through a catalyst.
struct FanPart;

#[mod_api::horizon_part]
impl BlockPart for FanPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for FanPart {
    /// The fan's template carries no vanilla block entity, so this
    /// declaration makes the game create ours (an empty compound).
    fn block_entity(
        &self,
        _level: LevelSide,
        _event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        Some(Compound::new())
    }

    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        let Some(state) = level.block_state(&*host, pos) else {
            return;
        };
        let Some(text) = host.block_state_string(state) else {
            return;
        };
        let Some(live) = crate::parse_state(&text) else {
            return;
        };
        if live.speed.is_empty() || live.speed == "stop" {
            return;
        }
        let Some(step) = facing_step(facing_of(&text)) else {
            return;
        };
        // Blowing along the facing on fwd, drawing the air back on rev.
        let blowing = live.speed == "fwd";
        // The first catalyst along the path sets the processing type.
        let path: Vec<String> = (1..=runtime::FAN_RANGE)
            .map(|i| {
                let at = [
                    pos[0] + step[0] * i,
                    pos[1] + step[1] * i,
                    pos[2] + step[2] * i,
                ];
                match level.block_state(&*host, at) {
                    Some(state) => host.block_state_string(state).unwrap_or_default(),
                    None => String::new(),
                }
            })
            .collect();
        let refs: Vec<&str> = path.iter().map(String::as_str).collect();
        let catalyst = runtime::first_catalyst(&refs);
        let (lo, hi) = airflow_box(pos, step);
        let entities = level.entities_in(&*host, lo, hi).unwrap_or_default();
        // A reversed fan draws the air (and what it carries) toward itself:
        // the query box is on the intake side, so the push flips. The air
        // imposes a terminal speed; without it the impulse compounds and an
        // item tunnels through the airflow instead of being carried.
        let direction = if blowing {
            step
        } else {
            [-step[0], -step[1], -step[2]]
        };
        let unit = [
            f64::from(direction[0]),
            f64::from(direction[1]),
            f64::from(direction[2]),
        ];
        for entity in &entities {
            let along = entity
                .velocity(&*host)
                .map_or(0.0, |v| v[0] * unit[0] + v[1] * unit[1] + v[2] * unit[2]);
            if let Some(magnitude) = runtime::fan_push(along) {
                let delta = [
                    unit[0] * magnitude,
                    unit[1] * magnitude,
                    unit[2] * magnitude,
                ];
                entity.push(host, delta);
            }
        }
        let Some((processing, catalyst_index)) = catalyst else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let center = [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]) + 0.5,
            f64::from(pos[2]) + 0.5,
        ];
        let mut nearest: Option<(String, String, ItemEntityRef, f64, [f64; 3])> = None;
        for entity in entities {
            let Some(item) = host.item_entity(entity) else {
                continue;
            };
            let Some(stack) = item.stack(&*host) else {
                continue;
            };
            let Some(position) = entity.position(&*host) else {
                continue;
            };
            let index = airflow_index(position, pos, step);
            if !runtime::in_airflow_window(index, catalyst_index, blowing) {
                continue;
            }
            let Some(uuid) = entity.known_uuid(&*host) else {
                continue;
            };
            let distance = (position[0] - center[0]).powi(2)
                + (position[1] - center[1]).powi(2)
                + (position[2] - center[2]).powi(2);
            if nearest.as_ref().is_none_or(|best| distance < best.3) {
                nearest = Some((
                    format!("{uuid:032x}"),
                    stack.item().id(&*host),
                    item,
                    distance,
                    position,
                ));
            }
        }
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let mut state = runtime::FanState::default();
        if let Some(Tag::Int(progress)) = saved.get(FAN_PROGRESS) {
            state.progress = i64::from(*progress);
        }
        if let Some(Tag::String(target)) = saved.get(FAN_TARGET) {
            let target = target.to_string_lossy();
            if !target.is_empty() {
                state.target = Some(target);
            }
        }
        let before = state.clone();
        let target = nearest
            .as_ref()
            .map(|(uuid, item, _, _, _)| (uuid.as_str(), item.as_str()));
        let tick = runtime::tick_fan(&mut state, Some(processing), target);
        let persisted = tick != runtime::FanTick::Idle || state != before;
        if persisted && let Tag::Compound(map) = &mut saved {
            map.insert(FAN_PROGRESS.into(), Tag::Int(state.progress as i32));
            match &state.target {
                Some(target) => {
                    map.insert(FAN_TARGET.into(), Tag::String(target.as_str().into()));
                }
                None => {
                    // A compound key is a JavaString, which cannot be named
                    // here, so the stale target is dropped by its text.
                    map.retain(|key, _| key.to_string_lossy() != FAN_TARGET);
                }
            }
        } else if !persisted {
            // Nothing was written: keep the tick from dirtying the chunk.
            *event.reply = BlockEntityTickReply::Unchanged;
        }
        if let Tag::Compound(nbt) = saved {
            event.entity.nbt = nbt;
        }
        if let (runtime::FanTick::Processed(recipe), Some((_, _, item, _, position))) =
            (tick, nearest)
        {
            apply_fan_recipe(host, level, item, position, recipe);
        }
    }
}
