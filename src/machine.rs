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
use mod_api::BlockUpdateFlags;
use mod_api::CanPlaceItemEvent;
use mod_api::Compound;
use mod_api::Direction;
use mod_api::FLUIDS;
use mod_api::FluidIdentity;
use mod_api::FluidResource;
use mod_api::FluidStack;
use mod_api::Host;
use mod_api::HostBlockStates;
use mod_api::HostTransaction;
use mod_api::Identifier;
use mod_api::ItemEntityRef;
use mod_api::ItemPlace;
use mod_api::ItemResource;
use mod_api::ItemStack;
use mod_api::LevelRef;
use mod_api::LevelSide;
use mod_api::ModContainer;
use mod_api::ModFluidTanks;
use mod_api::Registrar;
use mod_api::RegistrationContext;
use mod_api::RightClickBlockEvent;
use mod_api::ServerHost;
use mod_api::Tag;

use crate::runtime;
use crate::runtime::DrillState;
use crate::runtime::MillstoneState;
use crate::runtime::PressState;
use crate::runtime::SawState;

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

/// A right click on the millstone: a held millable item goes into the input
/// slot, an empty hand hands every output to the player.
pub fn click(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    click_machine(
        host,
        level,
        pos,
        event,
        MachineSlots {
            input: MILLSTONE_INPUT,
            slots: MILLSTONE_SLOTS,
            take_from: MILLSTONE_INPUT + 1,
        },
        |id| runtime::milling_for(id).is_some(),
    )
}

/// A right click on the saw: a held cuttable item goes into the input slot,
/// an empty hand hands every output to the player.
pub fn click_saw(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    click_machine(
        host,
        level,
        pos,
        event,
        MachineSlots {
            input: SAW_INPUT,
            slots: SAW_SLOTS,
            take_from: SAW_INPUT + 1,
        },
        |id| runtime::sawing_for(id).is_some(),
    )
}

/// A machine's slot layout: the slot a held item fills, the slot count, and
/// the first slot an empty hand takes from (the outputs).
struct MachineSlots {
    input: usize,
    slots: usize,
    take_from: usize,
}

/// A right click on a machine whose input is `layout.input`, in one
/// transaction so a refused half moves nothing: a held item `accepts` goes
/// into the input slot (as much as fits), an empty hand hands every slot from
/// `layout.take_from` to the player (`/give` semantics).
fn click_machine(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
    layout: MachineSlots,
    accepts: fn(&str) -> bool,
) -> bool {
    let Some(entity) = host.block_entity(level, pos) else {
        return false;
    };
    let click = &event.click;
    let Some(held) = click.stack.filter(|stack| stack.count() > 0) else {
        return take_output(host, entity, event, layout.take_from, layout.slots);
    };
    let id = held.item().id(&*host);
    if !accepts(&id) {
        return false;
    }
    insert_held(host, entity, event, layout.input)
}

/// Puts the clicked stack into `slot` in one transaction, as much as fits and
/// merging with the same item, taking it from the player's hand: a refused
/// half moves nothing.
fn insert_held(
    host: &mut dyn ServerHost,
    entity: BlockEntityRef,
    event: &RightClickBlockEvent<'_>,
    slot: usize,
) -> bool {
    let click = &event.click;
    let Some(held) = click.stack.filter(|stack| stack.count() > 0) else {
        return false;
    };
    let hand = ItemPlace::PlayerHand {
        player: click.player,
        hand: click.hand,
    };
    host.transaction(|host, tx| -> Result<bool, ()> {
        let current = entity.item_slot(&*host, slot as u32).map_err(|_| ())?;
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
        entity
            .set_item_slot(&mut *host, tx, slot as u32, Some(after))
            .map_err(|_| ())?;
        let _ = entity.set_changed(&mut *host);
        Ok(true)
    })
    .unwrap_or(false)
}

/// Takes every output slot from `first` to `slots - 1` into the player's
/// inventory, one transaction: a refused give leaves the slot in place.
fn take_output(
    host: &mut dyn ServerHost,
    entity: BlockEntityRef,
    event: &RightClickBlockEvent<'_>,
    first: usize,
    slots: usize,
) -> bool {
    host.transaction(|host, tx| -> Result<bool, ()> {
        let Some(player) = host.player(event.click.player) else {
            return Ok(false);
        };
        let mut taken = false;
        for slot in first..slots {
            let Ok(Some(stack)) = entity.item_slot(&*host, slot as u32) else {
                continue;
            };
            player.give_stack(host, stack).map_err(|_| ())?;
            entity
                .set_item_slot(&mut *host, tx, slot as u32, None)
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

/// The press's slots: one input, then the output slots.
const PRESS_INPUT: usize = 0;
/// The press's block entity slot count (input + the runtime's outputs).
const PRESS_SLOTS: usize = 1 + runtime::PRESS_OUTPUT_SLOTS;
/// The saved progress key, in the block entity's own compound.
const PRESS_PROGRESS: &str = "Progress";

/// Declares the block entity type and container of
/// `create_reborn:mechanical_press` and attaches the part.
pub fn register_press(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::PRESS);
    r.block_container(&block, press_container());
    let kind = r
        .block_entity_type("mechanical_press")
        .blocks(&["mechanical_press"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, PressPart) {
        context.refuse(&format!(
            "create_reborn: the mechanical press block entity part was refused: {error}"
        ));
    }
}

/// The press's container: slot 0 is the input (automation may insert), the
/// rest are outputs (automation may take). No menu: upstream presses the item
/// in the world under its head, with no GUI of its own, and every face
/// reaches every slot.
fn press_container() -> ModContainer {
    let all: Vec<usize> = (0..PRESS_SLOTS).collect();
    ModContainer {
        slots: PRESS_SLOTS,
        faces: std::array::from_fn(|_| all.clone()),
        inputs: vec![PRESS_INPUT],
        outputs: (1..PRESS_SLOTS).collect(),
        menu: None,
    }
}

/// The press's saved state: progress from the compound, the stacks from the
/// slots.
fn read_press_state(items: &[Option<ItemStack>], saved: &Tag, host: &dyn Host) -> PressState {
    let mut state = PressState::default();
    if let Some(Tag::Int(progress)) = saved.get(PRESS_PROGRESS) {
        state.progress = i64::from(*progress);
    }
    state.input = items
        .get(PRESS_INPUT)
        .and_then(Option::as_ref)
        .map(|stack| entry_of(stack, host));
    for (index, slot) in state.outputs.iter_mut().enumerate() {
        *slot = items
            .get(PRESS_INPUT + 1 + index)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, host));
    }
    state
}

/// Writes the solved state back: the slots as stacks, the progress as an int.
fn write_press_state(
    host: &mut dyn ServerHost,
    items: &mut [Option<ItemStack>],
    saved: &mut Tag,
    state: &PressState,
) {
    if let Some(slot) = items.get_mut(PRESS_INPUT) {
        *slot = stack_of(state.input.as_ref(), host);
    }
    for (index, entry) in state.outputs.iter().enumerate() {
        if let Some(slot) = items.get_mut(PRESS_INPUT + 1 + index) {
            *slot = stack_of(entry.as_ref(), host);
        }
    }
    if let Tag::Compound(map) = saved {
        map.insert(PRESS_PROGRESS.into(), Tag::Int(state.progress as i32));
    }
}

/// A right click on the press: a held pressable item goes into the input
/// slot, an empty hand hands every output to the player.
pub fn click_press(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    click_machine(
        host,
        level,
        pos,
        event,
        MachineSlots {
            input: PRESS_INPUT,
            slots: PRESS_SLOTS,
            take_from: PRESS_INPUT + 1,
        },
        |id| runtime::pressing_for(id).is_some(),
    )
}

/// The press block entity: it owns the input/output slots and presses items
/// while the solver drives it.
struct PressPart;

#[mod_api::horizon_part]
impl BlockPart for PressPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for PressPart {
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
        if event.entity.items.len() != PRESS_SLOTS {
            event.entity.items.resize(PRESS_SLOTS, None);
        }
        let pos = event.pos;
        let rotating = match host.level(host.dimension()) {
            Some(level) => crate::rotating_at(&*host, level, pos),
            None => false,
        };
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let changed = {
            let mut state = read_press_state(&event.entity.items, &saved, &*host);
            let changed = runtime::tick_press(&mut state, rotating);
            if changed {
                write_press_state(host, &mut event.entity.items, &mut saved, &state);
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
/// The saw's slots: one input, then the output slots.
const SAW_INPUT: usize = 0;
/// The saw's block entity slot count (input + the runtime's outputs).
const SAW_SLOTS: usize = 1 + runtime::SAW_OUTPUT_SLOTS;
/// The saw's saved progress key, in the block entity's own compound.
const SAW_PROGRESS: &str = "Progress";

/// Declares the block entity type and container of
/// `create_reborn:mechanical_saw` and attaches the part.
pub fn register_saw(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::MECHANICAL_SAW);
    r.block_container(&block, saw_container());
    let kind = r
        .block_entity_type("mechanical_saw")
        .blocks(&["mechanical_saw"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, SawPart) {
        context.refuse(&format!(
            "create_reborn: the mechanical saw block entity part was refused: {error}"
        ));
    }
}

/// The saw's container: slot 0 is the input (automation may insert), the rest
/// are outputs (automation may take). No menu: the saw screen is not ported,
/// and every face reaches every slot.
fn saw_container() -> ModContainer {
    let all: Vec<usize> = (0..SAW_SLOTS).collect();
    ModContainer {
        slots: SAW_SLOTS,
        faces: std::array::from_fn(|_| all.clone()),
        inputs: vec![SAW_INPUT],
        outputs: (1..SAW_SLOTS).collect(),
        menu: None,
    }
}

/// The saw's saved state: progress from the compound, the stacks from the
/// slots.
fn read_saw_state(items: &[Option<ItemStack>], saved: &Tag, host: &dyn Host) -> SawState {
    let mut state = SawState::default();
    if let Some(Tag::Int(progress)) = saved.get(SAW_PROGRESS) {
        state.progress = i64::from(*progress);
    }
    state.input = items
        .get(SAW_INPUT)
        .and_then(Option::as_ref)
        .map(|stack| entry_of(stack, host));
    for (index, slot) in state.outputs.iter_mut().enumerate() {
        *slot = items
            .get(SAW_INPUT + 1 + index)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, host));
    }
    state
}

/// Writes the solved state back: the slots as stacks, the progress as an int.
fn write_saw_state(
    host: &mut dyn ServerHost,
    items: &mut [Option<ItemStack>],
    saved: &mut Tag,
    state: &SawState,
) {
    if let Some(slot) = items.get_mut(SAW_INPUT) {
        *slot = stack_of(state.input.as_ref(), host);
    }
    for (index, entry) in state.outputs.iter().enumerate() {
        if let Some(slot) = items.get_mut(SAW_INPUT + 1 + index) {
            *slot = stack_of(entry.as_ref(), host);
        }
    }
    if let Tag::Compound(map) = saved {
        map.insert(SAW_PROGRESS.into(), Tag::Int(state.progress as i32));
    }
}

/// The saw block entity: it owns the input/output slots and cuts items while
/// the solver drives the block.
struct SawPart;

#[mod_api::horizon_part]
impl BlockPart for SawPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for SawPart {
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
        if event.entity.items.len() != SAW_SLOTS {
            event.entity.items.resize(SAW_SLOTS, None);
        }
        let pos = event.pos;
        let rotating = match host.level(host.dimension()) {
            Some(level) => crate::rotating_at(&*host, level, pos),
            None => false,
        };
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let changed = {
            let mut state = read_saw_state(&event.entity.items, &saved, &*host);
            let changed = runtime::tick_saw(&mut state, rotating);
            if changed {
                write_saw_state(host, &mut event.entity.items, &mut saved, &state);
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

/// The drill's output slot count: its container holds the collected drops.
const DRILL_SLOTS: usize = runtime::DRILL_OUTPUT_SLOTS;
/// The drill's saved progress key, in the block entity's own compound.
const DRILL_PROGRESS: &str = "Progress";
/// The drill's saved target key: the block id it is breaking, so progress
/// survives the read-modify-write of a tick and accumulates to the break.
const DRILL_TARGET: &str = "Target";

/// Declares the block entity type and container of
/// `create_reborn:mechanical_drill` and attaches the part.
pub fn register_drill(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::MECHANICAL_DRILL);
    r.block_container(&block, drill_container());
    let kind = r
        .block_entity_type("mechanical_drill")
        .blocks(&["mechanical_drill"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, DrillPart) {
        context.refuse(&format!(
            "create_reborn: the mechanical drill block entity part was refused: {error}"
        ));
    }
}

/// The drill's container: every slot is an output (the drill collects what it
/// breaks and automation may take it). No menu and no input; every face
/// reaches every slot.
fn drill_container() -> ModContainer {
    let all: Vec<usize> = (0..DRILL_SLOTS).collect();
    ModContainer {
        slots: DRILL_SLOTS,
        faces: std::array::from_fn(|_| all.clone()),
        inputs: Vec::new(),
        outputs: all,
        menu: None,
    }
}

/// A right-click on the drill: an empty hand takes the collected drops.
pub fn click_drill(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    if event
        .click
        .stack
        .as_ref()
        .is_some_and(|stack| stack.count() > 0)
    {
        return false;
    }
    let Some(entity) = host.block_entity(level, pos) else {
        return false;
    };
    take_output(host, entity, event, 0, DRILL_SLOTS)
}

/// The drill's saved state: progress and target from the compound, the
/// collected stacks from the slots.
fn read_drill_state(items: &[Option<ItemStack>], saved: &Tag, host: &dyn Host) -> DrillState {
    let mut state = DrillState::default();
    if let Some(Tag::Int(progress)) = saved.get(DRILL_PROGRESS) {
        state.progress = i64::from(*progress);
    }
    if let Some(Tag::String(target)) = saved.get(DRILL_TARGET) {
        let target = target.to_string_lossy();
        if !target.is_empty() {
            state.target = Some(target);
        }
    }
    for (index, slot) in state.outputs.iter_mut().enumerate() {
        *slot = items
            .get(index)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, host));
    }
    state
}

/// Writes the saved state back: the collected slots, the progress and target.
fn write_drill_state(
    host: &mut dyn ServerHost,
    items: &mut [Option<ItemStack>],
    saved: &mut Tag,
    state: &DrillState,
) {
    for (index, entry) in state.outputs.iter().enumerate() {
        if let Some(slot) = items.get_mut(index) {
            *slot = stack_of(entry.as_ref(), host);
        }
    }
    if let Tag::Compound(map) = saved {
        map.insert(DRILL_PROGRESS.into(), Tag::Int(state.progress as i32));
        match &state.target {
            Some(target) => {
                map.insert(DRILL_TARGET.into(), Tag::String(target.as_str().into()));
            }
            None => {
                // A compound key is a JavaString, which cannot be named here,
                // so a cleared target is dropped by its text.
                map.retain(|key, _| key.to_string_lossy() != DRILL_TARGET);
            }
        }
    }
}

/// Whether a block-state string names an air block: the drill has no target.
fn is_air(text: &str) -> bool {
    let name = text.split('[').next().unwrap_or(text);
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

/// The drill block entity: it owns the output slots, faces a block and breaks
/// it while the solver drives the drill.
struct DrillPart;

#[mod_api::horizon_part]
impl BlockPart for DrillPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for DrillPart {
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
        if event.entity.items.len() != DRILL_SLOTS {
            event.entity.items.resize(DRILL_SLOTS, None);
        }
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        // The drill's own facing and speed come from its block state.
        let Some(own_state) = level.block_state(&*host, pos) else {
            return;
        };
        let Some(own_text) = host.block_state_string(own_state) else {
            return;
        };
        let Some(live) = crate::parse_state(&own_text) else {
            return;
        };
        let rotating = !live.speed.is_empty() && live.speed != "stop";
        // The block it faces, read from the cell one step along `facing`.
        let mut target: Option<([i32; 3], String)> = None;
        if let Some(step) = facing_step(facing_of(&own_text)) {
            let at = [pos[0] + step[0], pos[1] + step[1], pos[2] + step[2]];
            if let Some(state) = level.block_state(&*host, at)
                && let Some(text) = host.block_state_string(state)
            {
                target = Some((at, text));
            }
        }
        let target_id = target
            .as_ref()
            .map(|(_, text)| text.as_str())
            .filter(|text| !is_air(text));
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let mut state = read_drill_state(&event.entity.items, &saved, &*host);
        let before = state.clone();
        let tick = runtime::tick_drill(&mut state, rotating, target_id);
        let mut broke = false;
        if tick == runtime::DrillTick::Break
            && let Some((at, _)) = target
            && let Ok(Some(stacks)) = level.destroy_block(host, at, true, None, true)
        {
            // The game's own break path: loot, block-drop hooks and the tool
            // context run once; `collect` hands the drops back instead of
            // spawning them, so the drill can store them.
            broke = true;
            let drops: Vec<(String, u32)> =
                stacks.iter().map(|stack| entry_of(stack, &*host)).collect();
            let left = runtime::drill_add(&mut state.outputs, &drops);
            // Whatever the container cannot hold spills at the broken cell as
            // item entities, never lost.
            for (id, count) in left {
                let Ok(identifier) = Identifier::parse(&id) else {
                    continue;
                };
                let Some(key) = host.item_key(&identifier) else {
                    continue;
                };
                let Some(stack) = ItemStack::new(key, count) else {
                    continue;
                };
                let _ = level.spawn_item(
                    host,
                    f64::from(at[0]) + 0.5,
                    f64::from(at[1]) + 0.5,
                    f64::from(at[2]) + 0.5,
                    stack,
                    10,
                );
            }
        }
        let changed = broke || state != before;
        if changed {
            write_drill_state(host, &mut event.entity.items, &mut saved, &state);
        }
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

/// The direction a `facing` property names.
fn facing_direction(facing: &str) -> Option<Direction> {
    match facing {
        "east" => Some(Direction::East),
        "west" => Some(Direction::West),
        "up" => Some(Direction::Up),
        "down" => Some(Direction::Down),
        "south" => Some(Direction::South),
        "north" => Some(Direction::North),
        _ => None,
    }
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

/// The deployer's hand slot: the one stack it applies.
const DEPLOYER_HAND: usize = 0;
/// The deployer's filter slot: the stack the hand must match to be used
/// (upstream's filter is a value-box behaviour, not an item-handler slot; the
/// port keeps it as a slot no face reaches, written by `/crb deployer filter`).
const DEPLOYER_FILTER: usize = 1;
/// The deployer's overflow slot: a hand stack pushed out for missing the
/// filter. Automation may take from it and never insert into it (upstream's
/// `overflowItems` list; this port keeps one slot).
const DEPLOYER_OVERFLOW: usize = 2;
/// The deployer's slot count (hand + filter + overflow).
const DEPLOYER_SLOTS: usize = 3;
/// The deployer's saved cycle key, in the block entity's own compound.
const DEPLOYER_COOLDOWN: &str = "Cooldown";
/// The deployer's saved click mode ("use" or "harvest"), in the same compound.
const DEPLOYER_MODE: &str = "Mode";
/// The damage type of the deployer's attack: a player's own hit.
const PLAYER_ATTACK: &str = "minecraft:player_attack";

/// Declares the block entity type and container of
/// `create_reborn:deployer` and attaches the part.
pub fn register_deployer(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::DEPLOYER);
    r.block_container(&block, deployer_container());
    let kind = r
        .block_entity_type("deployer")
        .blocks(&["deployer"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, DeployerPart) {
        context.refuse(&format!(
            "create_reborn: the deployer block entity part was refused: {error}"
        ));
    }
}

/// The deployer's container: a hand slot automation may both fill and empty
/// (the jar's ponder: items can be inserted, and overflow extracted), and the
/// overflow slot it may only empty (upstream's `DeployerItemHandler` lists the
/// overflow entries before the held stack and refuses inserting into them).
/// The filter slot is saved with the entity but reached by no face: upstream
/// keeps the filter outside the item handler, and `/crb deployer filter`
/// writes it. No menu: the deployer screen is not ported.
fn deployer_container() -> ModContainer {
    ModContainer {
        slots: DEPLOYER_SLOTS,
        faces: std::array::from_fn(|_| vec![DEPLOYER_OVERFLOW, DEPLOYER_HAND]),
        inputs: vec![DEPLOYER_HAND],
        outputs: vec![DEPLOYER_HAND, DEPLOYER_OVERFLOW],
        menu: None,
    }
}

/// A right click on the deployer: a held item goes into its hand, an empty
/// hand takes the hand stack back. A held wrench flips the saved click mode
/// instead (upstream's wrench toggle; jar ponder text_2), and `/crb deployer
/// mode` stays as the command aid. A hand insert of an item the filter refuses
/// is refused here too, as the container's own admission rule refuses it for
/// automation (the click is consumed either way, like upstream's use).
pub fn click_deployer(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    let held = event.click.stack.filter(|stack| stack.count() > 0);
    if held.is_some_and(|stack| stack.item().id(&*host) == crate::WRENCH) {
        return toggle_deployer_mode(host, level, pos);
    }
    let saved_filter = match host.block_entity(level, pos) {
        Some(entity) => entity
            .item_slot(&*host, DEPLOYER_FILTER as u32)
            .ok()
            .flatten(),
        None => None,
    };
    let filter = saved_filter.map(|stack| stack.item().id(&*host));
    if let (Some(filter), Some(held)) = (filter.as_deref(), event.click.stack)
        && held.count() > 0
        && held.item().id(&*host) != filter
    {
        return true;
    }
    click_machine(
        host,
        level,
        pos,
        event,
        MachineSlots {
            input: DEPLOYER_HAND,
            // The take range is the hand alone: the filter is not a click slot.
            slots: DEPLOYER_HAND + 1,
            take_from: DEPLOYER_HAND,
        },
        |_| true,
    )
}

/// The `/crb deployer` reply for `pos`, or None when there is no deployer:
/// the redstone input, the hand stack, the cycle cooldown, the filter, the
/// target block two cells ahead and the overflow stack.
pub fn deployer_readout(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
) -> Option<String> {
    let own = level
        .block_state(&*host, pos)
        .and_then(|state| host.block_state_string(state))?;
    if crate::block_name(&own) != crate::DEPLOYER {
        return None;
    }
    let step = facing_step(facing_of(&own)).unwrap_or([0, 0, 1]);
    let target_at = crate::add(pos, [step[0] * 2, step[1] * 2, step[2] * 2]);
    let target = level
        .block_state(&*host, target_at)
        .and_then(|state| host.block_state_string(state))
        .unwrap_or_else(|| "none".to_owned());
    let entity = host.block_entity(level, pos)?;
    let hand = entity
        .item_slot(&*host, DEPLOYER_HAND as u32)
        .ok()
        .flatten()
        .map(|stack| {
            let (id, count) = entry_of(&stack, &*host);
            format!("{id} x{count}")
        })
        .unwrap_or_else(|| "empty".to_owned());
    let saved = Tag::Compound(entity.data(&*host).unwrap_or_default());
    let cooldown = match saved.get(DEPLOYER_COOLDOWN) {
        Some(Tag::Int(cooldown)) => *cooldown,
        _ => 0,
    };
    let mode = match saved.get(DEPLOYER_MODE) {
        Some(Tag::String(mode)) => mode.to_string_lossy(),
        _ => runtime::DeployerMode::Use.as_str().to_owned(),
    };
    let filter = entity
        .item_slot(&*host, DEPLOYER_FILTER as u32)
        .ok()
        .flatten()
        .map(|stack| entry_of(&stack, &*host).0)
        .unwrap_or_else(|| "none".to_owned());
    let overflow = entity
        .item_slot(&*host, DEPLOYER_OVERFLOW as u32)
        .ok()
        .flatten()
        .map(|stack| {
            let (id, count) = entry_of(&stack, &*host);
            format!("{id} x{count}")
        })
        .unwrap_or_else(|| "empty".to_owned());
    let powered = level.has_neighbor_signal(&*host, pos);
    Some(format!(
        "crb_deployer {} at {} {} {} powered={powered} hand={hand} cooldown={cooldown} mode={mode} filter={filter} target={target} overflow={overflow}",
        crate::DEPLOYER,
        pos[0],
        pos[1],
        pos[2]
    ))
}

/// Sets the deployer's saved click mode: the `/crb deployer mode` command.
/// Returns the reply line (a refusal by name when no deployer is at `pos`).
pub fn set_deployer_mode(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    mode: runtime::DeployerMode,
) -> String {
    let own = level
        .block_state(&*host, pos)
        .and_then(|state| host.block_state_string(state));
    if own.as_deref().map(crate::block_name) != Some(crate::DEPLOYER) {
        return format!(
            "crb_deployer_mode refused: no deployer at {} {} {}",
            pos[0], pos[1], pos[2]
        );
    }
    let Some(entity) = host.block_entity(level, pos) else {
        return format!(
            "crb_deployer_mode refused: no block entity at {} {} {}",
            pos[0], pos[1], pos[2]
        );
    };
    let mut data = Compound::new();
    data.insert(DEPLOYER_MODE.into(), Tag::String(mode.as_str().into()));
    match entity.merge_data(&mut *host, data) {
        Ok(_) => format!(
            "crb_deployer_mode {} at {} {} {} mode={}",
            crate::DEPLOYER,
            pos[0],
            pos[1],
            pos[2],
            mode.as_str()
        ),
        Err(error) => format!("crb_deployer_mode refused: {error:?}"),
    }
}

/// Flips the deployer's saved click mode: the wrench click (upstream toggles
/// between imitating a right-click and a left-click with a wrench, jar ponder
/// text_2). Returns false when no deployer block entity is there to write.
fn toggle_deployer_mode(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(entity) = host.block_entity(level, pos) else {
        return false;
    };
    let saved = Tag::Compound(entity.data(&*host).unwrap_or_default());
    let mode = match saved.get(DEPLOYER_MODE) {
        Some(Tag::String(mode)) => {
            let text = mode.to_string_lossy();
            runtime::DeployerMode::parse(&text).unwrap_or_default()
        }
        _ => runtime::DeployerMode::default(),
    };
    let next = mode.toggled();
    let mut data = Compound::new();
    data.insert(DEPLOYER_MODE.into(), Tag::String(next.as_str().into()));
    entity.merge_data(&mut *host, data).is_ok()
}

/// Sets the deployer's filter slot: the `/crb deployer filter` command copies
/// the player's held stack here (an empty held stack clears it). Returns the
/// reply line (a refusal by name when no deployer is at `pos`).
pub fn set_deployer_filter(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    stack: Option<ItemStack>,
) -> String {
    let own = level
        .block_state(&*host, pos)
        .and_then(|state| host.block_state_string(state));
    if own.as_deref().map(crate::block_name) != Some(crate::DEPLOYER) {
        return format!(
            "crb_deployer_filter refused: no deployer at {} {} {}",
            pos[0], pos[1], pos[2]
        );
    }
    let Some(entity) = host.block_entity(level, pos) else {
        return format!(
            "crb_deployer_filter refused: no block entity at {} {} {}",
            pos[0], pos[1], pos[2]
        );
    };
    let filter = stack
        .as_ref()
        .map(|stack| stack.item().id(&*host))
        .unwrap_or_else(|| "none".to_owned());
    let written = host.transaction(|host, tx| -> Result<bool, ()> {
        entity
            .set_item_slot(&mut *host, tx, DEPLOYER_FILTER as u32, stack)
            .map_err(|_| ())?;
        let _ = entity.set_changed(&mut *host);
        Ok(true)
    });
    match written {
        Ok(true) => format!(
            "crb_deployer_filter {} at {} {} {} filter={filter}",
            crate::DEPLOYER,
            pos[0],
            pos[1],
            pos[2]
        ),
        _ => format!(
            "crb_deployer_filter refused: the filter slot write was refused at {} {} {}",
            pos[0], pos[1], pos[2]
        ),
    }
}

/// Whether the deployer at `source` refuses extracting `item`: a set filter
/// lets only non-matching items out (jar ponder text_15), the extraction half
/// of the filter. Any other source container is not ours and never refuses.
pub fn deployer_extract_refused(host: &dyn Host, source: [i32; 3], item: &str) -> bool {
    let Some(level) = host.level(host.dimension()) else {
        return false;
    };
    let name = level
        .block_state(host, source)
        .and_then(|state| host.block_state_string(state));
    if name.as_deref().map(crate::block_name) != Some(crate::DEPLOYER) {
        return false;
    }
    let filter = host
        .block_entity(level, source)
        .and_then(|entity| {
            entity
                .item_slot(host, DEPLOYER_FILTER as u32)
                .ok()
                .flatten()
        })
        .map(|stack| stack.item().id(host));
    runtime::deployer_extract_refused(filter.as_deref(), item)
}

/// Writes one applied block state at `at`: the deployer's product.
fn write_application(host: &mut dyn ServerHost, level: LevelRef, at: [i32; 3], text: &str) -> bool {
    let Some(state) = host.block_state_id(text) else {
        return false;
    };
    matches!(
        level.set_block(
            host,
            at,
            state,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        ),
        Ok(true)
    )
}

/// The deployer block entity: its hand, its cycle, and the target application.
struct DeployerPart;

#[mod_api::horizon_part]
impl BlockPart for DeployerPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for DeployerPart {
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

    /// The filter admits only a matching stack into the hand (jar ponder
    /// text_14: "Only items matching the filter can now be inserted"). The
    /// filter slot itself is reached by no face, so a refusal there is only a
    /// guard. `#[horizon_part]` subscribes this hook from the method itself.
    fn can_place_item(&self, event: &mut CanPlaceItemEvent<'_>) -> Option<bool> {
        if event.slot as usize != DEPLOYER_HAND {
            return Some(false);
        }
        let filter = event
            .entity
            .items
            .get(DEPLOYER_FILTER)
            .and_then(Option::as_ref);
        match filter {
            Some(filter) if !filter.same_item(event.stack) => Some(false),
            _ => None,
        }
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.items.len() != DEPLOYER_SLOTS {
            event.entity.items.resize(DEPLOYER_SLOTS, None);
        }
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        let Some(own) = level
            .block_state(&*host, pos)
            .and_then(|state| host.block_state_string(state))
        else {
            return;
        };
        let Some(step) = facing_step(facing_of(&own)) else {
            return;
        };
        let rotating = crate::rotating_at(&*host, level, pos);
        // The redstone input: a powered deployer waits (upstream's
        // `redstoneLocked` skips `start()`).
        let powered = level.has_neighbor_signal(&*host, pos);
        let target_at = crate::add(pos, [step[0] * 2, step[1] * 2, step[2] * 2]);
        let target_state = level.block_state(&*host, target_at);
        let target_text = target_state.and_then(|state| host.block_state_string(state));
        let replaceable = target_state
            .and_then(|state| host.block_states().replaceable(state))
            .unwrap_or(false);
        let target = target_text.as_deref().map(|text| {
            let live = crate::parse_state(text);
            let axis = live
                .as_ref()
                .map_or(runtime::Axis::Y, |live| live.node.axis);
            let speed = live.map_or_else(String::new, |live| live.speed);
            (crate::block_name(text), axis, speed)
        });
        let hand_stack = event
            .entity
            .items
            .get(DEPLOYER_HAND)
            .and_then(Option::as_ref)
            .cloned();
        // The block the held item places, at its default state: a block item
        // fills a replaceable target instead of right-clicking the target.
        let held_block = hand_stack.as_ref().and_then(|stack| {
            let block = host.item_block(stack.item())?;
            let state = host.block_state_default(block)?;
            host.block_state_string(state)
        });
        // The left-click half: a living entity in the target cell is met
        // before the block behind it, as a player's attack is.
        let cell_lo = [
            f64::from(target_at[0]),
            f64::from(target_at[1]),
            f64::from(target_at[2]),
        ];
        let cell_hi = [cell_lo[0] + 1.0, cell_lo[1] + 1.0, cell_lo[2] + 1.0];
        let hit_target = level
            .entities_in(&*host, cell_lo, cell_hi)
            .unwrap_or_default()
            .into_iter()
            .find(|&entity| {
                let Some(living) = host.living(entity) else {
                    return false;
                };
                living.alive(&*host).unwrap_or(false)
            });
        let entity = match hit_target {
            Some(entity) if entity.invulnerable_time(&*host).unwrap_or(0) == 0 => {
                runtime::DeployerEntity::Hurtable
            }
            Some(_) => runtime::DeployerEntity::Invulnerable,
            None => runtime::DeployerEntity::None,
        };
        let target = target
            .as_ref()
            .map(|(id, axis, speed)| runtime::DeployerTarget {
                target: (*id, *axis, speed.as_str()),
                replaceable,
                held_block: held_block.as_deref(),
                entity,
            });
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let mut state = runtime::DeployerState::default();
        if let Some(Tag::Int(cooldown)) = saved.get(DEPLOYER_COOLDOWN) {
            state.cooldown = i64::from(*cooldown);
        }
        if let Some(Tag::String(mode)) = saved.get(DEPLOYER_MODE) {
            state.mode = runtime::DeployerMode::parse(&mode.to_string_lossy()).unwrap_or_default();
        }
        state.hand = hand_stack.as_ref().map(|stack| entry_of(stack, &*host));
        state.filter = event
            .entity
            .items
            .get(DEPLOYER_FILTER)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, &*host).0);
        state.overflow = event
            .entity
            .items
            .get(DEPLOYER_OVERFLOW)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, &*host));
        let before = state.clone();
        let tick = runtime::tick_deployer(&mut state, rotating, powered, target);
        let performed = match &tick {
            runtime::DeployerTick::Applied { state: text } => {
                write_application(host, level, target_at, text)
            }
            runtime::DeployerTick::Use => {
                let face = facing_direction(facing_of(&own)).map(Direction::opposite);
                // The engine's right-click path for a connectionless actor:
                // the block's use, then the item's useOn. The clicked face is
                // the target's side toward the deployer.
                match (hand_stack.as_ref(), face) {
                    (Some(stack), Some(face)) => matches!(
                        level.use_item_on_block(host, target_at, stack.clone(), face),
                        Ok(result) if result.consumes_action()
                    ),
                    _ => false,
                }
            }
            runtime::DeployerTick::Harvest => match hand_stack.as_ref() {
                Some(stack) => matches!(
                    level.destroy_block(host, target_at, true, Some(stack), false),
                    Ok(Some(_))
                ),
                None => false,
            },
            runtime::DeployerTick::Attack { damage } => match hit_target {
                Some(entity) => {
                    let hit = entity.hurt(host, PLAYER_ATTACK, *damage, None, None);
                    matches!(hit, Some(true))
                }
                None => false,
            },
            runtime::DeployerTick::Eject => true,
            runtime::DeployerTick::Idle => true,
        };
        // A refused write keeps the hand for the next tick: nothing is
        // written back, so the entity and the compound stay as they were.
        let changed = performed && state != before;
        if !changed {
            *event.reply = BlockEntityTickReply::Unchanged;
        } else {
            if let Some(slot) = event.entity.items.get_mut(DEPLOYER_HAND) {
                *slot = stack_of(state.hand.as_ref(), host);
            }
            if let Some(slot) = event.entity.items.get_mut(DEPLOYER_OVERFLOW) {
                *slot = stack_of(state.overflow.as_ref(), host);
            }
            if let Tag::Compound(map) = &mut saved {
                map.insert(DEPLOYER_COOLDOWN.into(), Tag::Int(state.cooldown as i32));
            }
        }
        if let Tag::Compound(nbt) = saved {
            event.entity.nbt = nbt;
        }
    }
}

/// The crushing wheel's slots: one input, then the output slots.
const CRUSHING_WHEEL_INPUT: usize = 0;
/// The crushing wheel's block entity slot count (input + the runtime's
/// outputs).
const CRUSHING_WHEEL_SLOTS: usize = 1 + runtime::CRUSHING_OUTPUT_SLOTS;
/// The saved progress key, in the block entity's own compound.
const CRUSHING_WHEEL_PROGRESS: &str = "Progress";

/// Declares the block entity type and container of
/// `create_reborn:crushing_wheel` and attaches the part.
pub fn register_crushing_wheel(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::CRUSHING_WHEEL);
    r.block_container(&block, crushing_wheel_container());
    let kind = r
        .block_entity_type("crushing_wheel")
        .blocks(&["crushing_wheel"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, CrushingWheelPart) {
        context.refuse(&format!(
            "create_reborn: the crushing wheel block entity part was refused: {error}"
        ));
    }
}

/// The crushing wheel's container: slot 0 is the input (automation may
/// insert), the rest are outputs (automation may take). No menu: upstream's
/// crushing wheels have no GUI, and every face reaches every slot.
fn crushing_wheel_container() -> ModContainer {
    let all: Vec<usize> = (0..CRUSHING_WHEEL_SLOTS).collect();
    ModContainer {
        slots: CRUSHING_WHEEL_SLOTS,
        faces: std::array::from_fn(|_| all.clone()),
        inputs: vec![CRUSHING_WHEEL_INPUT],
        outputs: (1..CRUSHING_WHEEL_SLOTS).collect(),
        menu: None,
    }
}

/// The crushing wheel's saved state: progress from the compound, the stacks
/// from the slots.
fn read_crushing_wheel_state(
    items: &[Option<ItemStack>],
    saved: &Tag,
    host: &dyn Host,
) -> runtime::CrushingWheelState {
    let mut state = runtime::CrushingWheelState::default();
    if let Some(Tag::Int(progress)) = saved.get(CRUSHING_WHEEL_PROGRESS) {
        state.progress = i64::from(*progress);
    }
    state.input = items
        .get(CRUSHING_WHEEL_INPUT)
        .and_then(Option::as_ref)
        .map(|stack| entry_of(stack, host));
    for (index, slot) in state.outputs.iter_mut().enumerate() {
        *slot = items
            .get(CRUSHING_WHEEL_INPUT + 1 + index)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, host));
    }
    state
}

/// Writes the solved state back: the slots as stacks, the progress as an int.
fn write_crushing_wheel_state(
    host: &mut dyn ServerHost,
    items: &mut [Option<ItemStack>],
    saved: &mut Tag,
    state: &runtime::CrushingWheelState,
) {
    if let Some(slot) = items.get_mut(CRUSHING_WHEEL_INPUT) {
        *slot = stack_of(state.input.as_ref(), host);
    }
    for (index, entry) in state.outputs.iter().enumerate() {
        if let Some(slot) = items.get_mut(CRUSHING_WHEEL_INPUT + 1 + index) {
            *slot = stack_of(entry.as_ref(), host);
        }
    }
    if let Tag::Compound(map) = saved {
        map.insert(
            CRUSHING_WHEEL_PROGRESS.into(),
            Tag::Int(state.progress as i32),
        );
    }
}

/// A right click on the crushing wheel: a held crushable item goes into the
/// input slot, an empty hand hands every output to the player.
pub fn click_crushing_wheel(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    click_machine(
        host,
        level,
        pos,
        event,
        MachineSlots {
            input: CRUSHING_WHEEL_INPUT,
            slots: CRUSHING_WHEEL_SLOTS,
            take_from: CRUSHING_WHEEL_INPUT + 1,
        },
        |id| runtime::crushing_for(id).is_some(),
    )
}

/// The crushing wheel block entity: it owns the input/output slots and crushes
/// items while the solver drives it.
struct CrushingWheelPart;

#[mod_api::horizon_part]
impl BlockPart for CrushingWheelPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for CrushingWheelPart {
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
        if event.entity.items.len() != CRUSHING_WHEEL_SLOTS {
            event.entity.items.resize(CRUSHING_WHEEL_SLOTS, None);
        }
        let pos = event.pos;
        let rotating = match host.level(host.dimension()) {
            Some(level) => crate::rotating_at(&*host, level, pos),
            None => false,
        };
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let changed = {
            let mut state = read_crushing_wheel_state(&event.entity.items, &saved, &*host);
            let changed = runtime::tick_crushing_wheel(&mut state, rotating);
            if changed {
                write_crushing_wheel_state(host, &mut event.entity.items, &mut saved, &state);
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

/// The basin's input slots: every ingredient of a carried mixing recipe fits.
const BASIN_INPUT_SLOTS: usize = runtime::BASIN_INPUT_SLOTS;
/// The basin's block entity slot count (inputs + the runtime's outputs).
const BASIN_SLOTS: usize = BASIN_INPUT_SLOTS + runtime::BASIN_OUTPUT_SLOTS;
/// The saved progress key, in the block entity's own compound.
const BASIN_PROGRESS: &str = "Progress";
/// The saved tank key, in the block entity's own compound: the game's tank
/// shape (a list of `{Fluid, Amount}`), what its fluid capability reads.
const BASIN_FLUIDS: &str = "fluids";
/// The basin's tank capacity as the declaration keeps it (millibuckets).
const BASIN_TANK_CAPACITY: i32 = runtime::BASIN_TANK_CAPACITY as i32;
/// One bucket, in millibuckets.
const BUCKET_VOLUME: u32 = 1000;
/// The empty bucket item id.
const EMPTY_BUCKET: &str = "minecraft:bucket";

/// Declares the block entity type, container and fluid tank of
/// `create_reborn:basin` and attaches the part.
pub fn register_basin(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::BASIN);
    r.block_container(&block, basin_container());
    r.block_fluids(&block, basin_tanks());
    let kind = r.block_entity_type("basin").blocks(&["basin"]).build();
    if let Err(error) = r.block_entity_part(&kind, BasinPart) {
        context.refuse(&format!(
            "create_reborn: the basin block entity part was refused: {error}"
        ));
    }
}

/// The basin's fluid declaration: one bucket-sized tank, reachable from every
/// face, that both fills and drains.
fn basin_tanks() -> ModFluidTanks {
    let mut tanks = ModFluidTanks::default();
    tanks.tanks = vec![BASIN_TANK_CAPACITY];
    tanks.faces = std::array::from_fn(|_| vec![0]);
    tanks.inputs = vec![0];
    tanks.outputs = vec![0];
    tanks
}

/// The basin's container: the first [`BASIN_INPUT_SLOTS`] are inputs
/// (automation may insert), the rest are outputs (automation may take). No
/// menu: upstream's basin has no GUI of its own, and every face reaches every
/// slot.
fn basin_container() -> ModContainer {
    let all: Vec<usize> = (0..BASIN_SLOTS).collect();
    ModContainer {
        slots: BASIN_SLOTS,
        faces: std::array::from_fn(|_| all.clone()),
        inputs: (0..BASIN_INPUT_SLOTS).collect(),
        outputs: (BASIN_INPUT_SLOTS..BASIN_SLOTS).collect(),
        menu: None,
    }
}

/// The basin's saved state: progress and tank from the compound, the stacks
/// from the slots.
fn read_basin_state(
    items: &[Option<ItemStack>],
    saved: &Tag,
    host: &dyn Host,
) -> runtime::BasinState {
    let mut state = runtime::BasinState::default();
    if let Some(Tag::Int(progress)) = saved.get(BASIN_PROGRESS) {
        state.progress = i64::from(*progress);
    }
    state.tank = read_saved_tank(saved);
    for (index, slot) in state.inputs.iter_mut().enumerate() {
        *slot = items
            .get(index)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, host));
    }
    for (index, slot) in state.outputs.iter_mut().enumerate() {
        *slot = items
            .get(BASIN_INPUT_SLOTS + index)
            .and_then(Option::as_ref)
            .map(|stack| entry_of(stack, host));
    }
    state
}

/// The first saved tank as (fluid id, millibuckets), or none.
fn read_saved_tank(saved: &Tag) -> Option<(String, u32)> {
    let Tag::List(tanks) = saved.get(BASIN_FLUIDS)? else {
        return None;
    };
    let Tag::Compound(entry) = tanks.first()? else {
        return None;
    };
    let Some(Tag::String(fluid)) = entry.get(&"Fluid".into()) else {
        return None;
    };
    let fluid = fluid.to_string_lossy();
    if fluid == "minecraft:empty" {
        return None;
    }
    let amount = match entry.get(&"Amount".into()) {
        Some(Tag::Int(amount)) if *amount > 0 => u32::try_from(*amount).unwrap_or(0),
        _ => 0,
    };
    (amount > 0).then_some((fluid, amount))
}

/// Writes `tank` back in the game's tank shape (empty as `minecraft:empty`,
/// so the tank numbers stay in place).
fn write_saved_tank(saved: &mut Tag, tank: Option<&(String, u32)>) {
    let Tag::Compound(map) = saved else {
        return;
    };
    let (fluid, amount) = match tank {
        Some((fluid, amount)) => (fluid.as_str(), i32::try_from(*amount).unwrap_or(i32::MAX)),
        None => ("minecraft:empty", 0),
    };
    let mut entry = Compound::new();
    entry.insert("Fluid".into(), Tag::String(fluid.into()));
    entry.insert("Amount".into(), Tag::Int(amount));
    map.insert(BASIN_FLUIDS.into(), Tag::List(vec![Tag::Compound(entry)]));
}

/// Writes the solved state back: the slots as stacks, the progress as an int,
/// the tank in the game's tank shape.
fn write_basin_state(
    host: &mut dyn ServerHost,
    items: &mut [Option<ItemStack>],
    saved: &mut Tag,
    state: &runtime::BasinState,
) {
    for (index, entry) in state.inputs.iter().enumerate() {
        if let Some(slot) = items.get_mut(index) {
            *slot = stack_of(entry.as_ref(), host);
        }
    }
    for (index, entry) in state.outputs.iter().enumerate() {
        if let Some(slot) = items.get_mut(BASIN_INPUT_SLOTS + index) {
            *slot = stack_of(entry.as_ref(), host);
        }
    }
    write_saved_tank(saved, state.tank.as_ref());
    if let Tag::Compound(map) = saved {
        map.insert(BASIN_PROGRESS.into(), Tag::Int(state.progress as i32));
    }
}

/// The driven state of the press over the basin at `pos`, or None when no
/// press sits two cells above it. The jar's press works on a basin below it
/// ("Pressing items held in a Basin will cause them to be Compacted"), and its
/// `facing` only sets the axis it is driven on, so any facing counts. A driven
/// press runs the basin's compacting table; a stopped one holds it.
fn press_above(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<bool> {
    let at = [pos[0], pos[1] + 2, pos[2]];
    let state = level.block_state(host, at)?;
    let text = host.block_state_string(state)?;
    let (name, props) = text.split_once('[').unwrap_or((text.as_str(), ""));
    if name != crate::PRESS {
        return None;
    }
    Some(props.contains("speed=fwd") || props.contains("speed=rev"))
}

/// The driven state of the mechanical mixer directly above the basin at
/// `pos`, or None when no mixer sits on it. Upstream's basin has no rotation
/// of its own: the mixer above it does the mixing (jar ponder "With a Mixer
/// and Basin, some Crafting Recipes can be automated"), and its `axis` only
/// sets the shaft face it is driven on. A driven mixer runs the basin's
/// mixing table; a stopped one adds nothing.
fn mixer_above(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<bool> {
    let at = [pos[0], pos[1] + 1, pos[2]];
    let state = level.block_state(host, at)?;
    let text = host.block_state_string(state)?;
    let (name, props) = text.split_once('[').unwrap_or((text.as_str(), ""));
    if name != crate::MIXER {
        return None;
    }
    Some(props.contains("speed=fwd") || props.contains("speed=rev"))
}

/// The heat level touching the block at `pos`: the strongest of its six
/// neighbours' sources ([`heat_at`]).
fn heat_beside(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> runtime::HeatLevel {
    let [x, y, z] = pos;
    [
        [x + 1, y, z],
        [x - 1, y, z],
        [x, y + 1, z],
        [x, y - 1, z],
        [x, y, z + 1],
        [x, y, z - 1],
    ]
    .into_iter()
    .map(|at| heat_at(host, level, at))
    .max()
    .unwrap_or_default()
}

/// The heat level of the block at `at`: a lit blaze burner's level from its
/// block entity, or a vanilla hot block's. Upstream's heat comes from its Blaze
/// Burner; the port also reads the vanilla members of the jar's
/// `passive_boiler_heaters` tag as full heat (the recorded substitute rule of
/// slice 36).
fn heat_at(host: &dyn ServerHost, level: LevelRef, at: [i32; 3]) -> runtime::HeatLevel {
    let Some(text) = level
        .block_state(host, at)
        .and_then(|state| host.block_state_string(state))
    else {
        return runtime::HeatLevel::None;
    };
    let (name, _) = text.split_once('[').unwrap_or((text.as_str(), ""));
    if name == crate::BLAZE_BURNER {
        let handle = host.block_entity(level, at);
        let saved = handle
            .and_then(|entity| entity.data(host))
            .unwrap_or_default();
        return read_burner_state(&Tag::Compound(saved)).heat();
    }
    if runtime::is_heat_source(name) {
        return runtime::HeatLevel::Superheated;
    }
    runtime::HeatLevel::None
}

/// A right click on the basin: a bucket pours into or draws from the tank, a
/// held mixing ingredient goes into the first input slot that holds it or is
/// empty, an empty hand hands the output to the player.
pub fn click_basin(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    let Some(entity) = host.block_entity(level, pos) else {
        return false;
    };
    if click_basin_bucket(host, level, pos, event) {
        return true;
    }
    let click = &event.click;
    let Some(held) = click.stack.filter(|stack| stack.count() > 0) else {
        return take_output(host, entity, event, BASIN_INPUT_SLOTS, BASIN_SLOTS);
    };
    let id = held.item().id(&*host);
    if !runtime::is_basin_ingredient(&id) {
        return false;
    }
    let target = (0..BASIN_INPUT_SLOTS).find(|&slot| match entity.item_slot(&*host, slot as u32) {
        Ok(None) => true,
        Ok(Some(stack)) => stack.same_item(held),
        Err(_) => false,
    });
    let Some(target) = target else {
        return false;
    };
    insert_held(host, entity, event, target)
}

/// A bucket click on the basin: a filled bucket pours one bucket into the
/// tank (the hand becomes empty), an empty bucket takes a whole bucket back.
/// Whether the click was a bucket click this handled.
fn click_basin_bucket(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    let click = &event.click;
    let Some(held) = click.stack.filter(|stack| stack.count() > 0) else {
        return false;
    };
    let held_id = held.item().id(&*host);
    if held_id == EMPTY_BUCKET {
        return drain_basin_bucket(host, level, pos, event);
    }
    let Some(fluid) = bucket_fluid(&held_id) else {
        return false;
    };
    fill_basin_bucket(host, level, pos, event, fluid)
}

/// The fluid a filled vanilla bucket carries.
fn bucket_fluid(bucket: &str) -> Option<&'static str> {
    match bucket {
        "minecraft:water_bucket" => Some("minecraft:water"),
        "minecraft:lava_bucket" => Some("minecraft:lava"),
        _ => None,
    }
}

/// The filled vanilla bucket of `fluid`.
fn fluid_bucket(fluid: &str) -> Option<&'static str> {
    match fluid {
        "minecraft:water" => Some("minecraft:water_bucket"),
        "minecraft:lava" => Some("minecraft:lava_bucket"),
        _ => None,
    }
}

/// One stack of the item `id`, resolved by the host.
fn item_stack(host: &mut dyn ServerHost, id: &str, count: u32) -> Option<ItemStack> {
    let id = Identifier::parse(id).ok()?;
    let key = host.item_key(&id)?;
    ItemStack::new(key, count)
}

/// Pours one bucket of `fluid` into the tank and turns the held filled bucket
/// into an empty one, in one transaction: a hand that does not swap rolls the
/// pour back. Only a whole bucket goes in - a part-filled tank is left alone
/// rather than spilling the rest.
fn fill_basin_bucket(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
    fluid: &str,
) -> bool {
    let Some(key) = host.fluid_key(fluid) else {
        return false;
    };
    let Some(empty) = item_stack(&mut *host, EMPTY_BUCKET, 1) else {
        return false;
    };
    let resource = FluidResource::of(&FluidStack::new(key, 1));
    let hand = ItemPlace::PlayerHand {
        player: event.click.player,
        hand: event.click.hand,
    };
    host.transaction(|host, tx| -> Result<bool, ()> {
        let Some(tanks) = level.capability(host, &FLUIDS, pos, None) else {
            return Ok(false);
        };
        let room = tanks
            .capacity(host, 0, &resource)
            .saturating_sub(tanks.amount(host, 0));
        if room < BUCKET_VOLUME {
            return Ok(false);
        }
        if tanks.insert(host, tx, 0, &resource, BUCKET_VOLUME) != BUCKET_VOLUME {
            return Err(());
        }
        if hand.exchange(host, tx, &ItemResource::of(&empty), 1) != 1 {
            return Err(());
        }
        Ok(true)
    })
    .unwrap_or(false)
}

/// Takes one whole bucket out of the tank into the held empty bucket, in one
/// transaction: a partial draw is put back, because an empty bucket holds no
/// fraction.
fn drain_basin_bucket(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    event: &RightClickBlockEvent<'_>,
) -> bool {
    let hand = ItemPlace::PlayerHand {
        player: event.click.player,
        hand: event.click.hand,
    };
    host.transaction(|host, tx| -> Result<bool, ()> {
        let Some(tanks) = level.capability(host, &FLUIDS, pos, None) else {
            return Ok(false);
        };
        let Some(resource) = tanks.resource(host, 0) else {
            return Ok(false);
        };
        if tanks.amount(host, 0) < BUCKET_VOLUME {
            return Ok(false);
        }
        let name = match resource.fluid() {
            FluidIdentity::Resolved(key) => key.id(&*host),
            FluidIdentity::Unresolved(fluid) => fluid.id(&*host),
            // `FluidIdentity` is non-exhaustive: a fluid this build cannot
            // name is not a bucket.
            _ => return Ok(false),
        };
        let Some(bucket) = fluid_bucket(&name) else {
            return Ok(false);
        };
        let Some(full) = item_stack(&mut *host, bucket, 1) else {
            return Ok(false);
        };
        if tanks.extract(host, tx, 0, &resource, BUCKET_VOLUME) != BUCKET_VOLUME {
            return Err(());
        }
        if hand.exchange(host, tx, &ItemResource::of(&full), 1) != 1 {
            return Err(());
        }
        Ok(true)
    })
    .unwrap_or(false)
}

/// The `/crb basin` reply for `pos`, or None when there is no basin: its tank
/// and mixing progress as the block entity keeps them.
pub fn basin_readout(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    let name = level
        .block_state(&*host, pos)
        .and_then(|state| host.block_state_string(state));
    if name.as_deref().map(crate::block_name) != Some(crate::BASIN) {
        return None;
    }
    let saved = Tag::Compound(
        host.block_entity(level, pos)
            .and_then(|entity| entity.data(&*host))
            .unwrap_or_default(),
    );
    let (fluid, amount) = match read_saved_tank(&saved) {
        Some((fluid, amount)) => (fluid, amount),
        None => ("empty".to_owned(), 0),
    };
    let progress = match saved.get(BASIN_PROGRESS) {
        Some(Tag::Int(progress)) => *progress,
        _ => 0,
    };
    let heat = heat_beside(&*host, level, pos);
    let at = format!("{} {} {}", pos[0], pos[1], pos[2]);
    let tank = format!("tank={fluid} {amount}/{}", runtime::BASIN_TANK_CAPACITY);
    Some(format!(
        "crb_basin create_reborn:basin at {at} {tank} progress={progress} heat={}",
        heat.as_str()
    ))
}

/// The basin block entity: it owns the input/output slots and mixes items
/// while it is driven or a driven mechanical mixer sits on it (a driven press
/// above it compacts instead).
struct BasinPart;

#[mod_api::horizon_part]
impl BlockPart for BasinPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for BasinPart {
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
        if event.entity.items.len() != BASIN_SLOTS {
            event.entity.items.resize(BASIN_SLOTS, None);
        }
        let pos = event.pos;
        let (rotating, press, mixer, heat) = match host.level(host.dimension()) {
            Some(level) => (
                crate::rotating_at(&*host, level, pos),
                press_above(&*host, level, pos),
                mixer_above(&*host, level, pos),
                heat_beside(&*host, level, pos),
            ),
            None => (false, None, None, runtime::HeatLevel::None),
        };
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let changed = {
            let mut state = read_basin_state(&event.entity.items, &saved, &*host);
            let changed = match press {
                Some(pressing) => runtime::tick_compacting(&mut state, pressing, heat),
                None => {
                    runtime::tick_basin(&mut state, runtime::mixing_drive(rotating, mixer), heat)
                }
            };
            if changed {
                write_basin_state(host, &mut event.entity.items, &mut saved, &state);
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

/// The blaze burner's fuel slot.
const BURNER_SLOT: usize = 0;
/// The blaze burner's block entity slot count.
const BURNER_SLOTS: usize = 1;
/// The saved remaining burn time key (ticks), in the block entity's compound.
const BURNER_BURN_TIME: &str = "BurnTime";
/// The saved burning fuel key: [`runtime::BurnerFuel::as_str`].
const BURNER_FUEL: &str = "Fuel";

/// Declares the block entity type and container of
/// `create_reborn:blaze_burner` and attaches the part.
pub fn register_burner(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::BLAZE_BURNER);
    r.block_container(&block, burner_container());
    let kind = r
        .block_entity_type("blaze_burner")
        .blocks(&["blaze_burner"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, BurnerPart) {
        context.refuse(&format!(
            "create_reborn: the blaze burner block entity part was refused: {error}"
        ));
    }
}

/// The blaze burner's container: its one fuel slot is reachable from every
/// face and automation may both insert and take the fuel.
fn burner_container() -> ModContainer {
    ModContainer {
        slots: BURNER_SLOTS,
        faces: std::array::from_fn(|_| vec![BURNER_SLOT]),
        inputs: vec![BURNER_SLOT],
        outputs: vec![BURNER_SLOT],
        menu: None,
    }
}

/// The burner's saved state: the burn time and fuel from the compound.
fn read_burner_state(saved: &Tag) -> runtime::BurnerState {
    let mut state = runtime::BurnerState::default();
    if let Some(Tag::Int(burn)) = saved.get(BURNER_BURN_TIME) {
        state.burn = i64::from(*burn);
    }
    if let Some(Tag::String(fuel)) = saved.get(BURNER_FUEL) {
        state.fuel = runtime::BurnerFuel::parse(&fuel.to_string_lossy());
    }
    state
}

/// Writes the burner state back into the compound (an absent fuel is a
/// removed key).
fn write_burner_state(saved: &mut Tag, state: &runtime::BurnerState) {
    let Tag::Compound(map) = saved else {
        return;
    };
    map.insert(BURNER_BURN_TIME.into(), Tag::Int(state.burn as i32));
    match state.fuel {
        Some(fuel) => {
            map.insert(BURNER_FUEL.into(), Tag::String(fuel.as_str().into()));
        }
        None => {
            // A compound key is a JavaString, which cannot be named here, so
            // the stale fuel is dropped by its text.
            map.retain(|key, _| key.to_string_lossy() != BURNER_FUEL);
        }
    }
}

/// A right click on the blaze burner: a held fuel goes into its fuel slot, an
/// empty hand takes the fuel back.
pub fn click_burner(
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
        return take_output(host, entity, event, BURNER_SLOT, BURNER_SLOTS);
    };
    let id = held.item().id(&*host);
    if runtime::burner_fuel(&id, host.item_burn_time(held.item())).is_none() {
        return false;
    }
    insert_held(host, entity, event, BURNER_SLOT)
}

/// The `/crb burner` reply for `pos`, or None when there is no blaze burner:
/// its burning fuel, remaining ticks and heat level.
pub fn burner_readout(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    let text = level
        .block_state(&*host, pos)
        .and_then(|state| host.block_state_string(state))?;
    if crate::block_name(&text) != crate::BLAZE_BURNER {
        return None;
    }
    let saved = Tag::Compound(
        host.block_entity(level, pos)
            .and_then(|entity| entity.data(&*host))
            .unwrap_or_default(),
    );
    let state = read_burner_state(&saved);
    let fuel = state.fuel.map_or("none", runtime::BurnerFuel::as_str);
    let at = format!("{} {} {}", pos[0], pos[1], pos[2]);
    Some(format!(
        "crb_burner create_reborn:blaze_burner at {at} fuel={fuel} burn={} heat={}",
        state.burn,
        state.heat().as_str()
    ))
}

/// The blaze burner block entity: it owns the fuel slot and burns it down.
struct BurnerPart;

#[mod_api::horizon_part]
impl BlockPart for BurnerPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for BurnerPart {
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
        if event.entity.items.len() != BURNER_SLOTS {
            event.entity.items.resize(BURNER_SLOTS, None);
        }
        let slot = event
            .entity
            .items
            .get(BURNER_SLOT)
            .and_then(|slot| slot.as_ref());
        let available = slot.and_then(|stack| {
            let id = stack.item().id(&*host);
            runtime::burner_fuel(&id, host.item_burn_time(stack.item()))
        });
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let mut state = read_burner_state(&saved);
        let before = state.clone();
        let consumed = runtime::tick_burner(&mut state, available);
        if consumed && let Some(slot) = event.entity.items.get_mut(BURNER_SLOT) {
            match slot {
                Some(stack) if stack.count() > 1 => {
                    let left = stack.count() - 1;
                    let _ = stack.set_count(left);
                }
                _ => *slot = None,
            }
        }
        let changed = consumed || state != before;
        if changed {
            write_burner_state(&mut saved, &state);
        }
        if let Tag::Compound(nbt) = saved {
            event.entity.nbt = nbt;
        }
        if !changed {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }
}

/// The depot's single stack slot.
const DEPOT_SLOT: usize = 0;
/// The depot's slot count (one stationary stack).
const DEPOT_SLOTS: usize = 1;

/// Declares the block entity type and container of `create_reborn:depot` and
/// attaches the part.
pub fn register_depot(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::DEPOT);
    r.block_container(&block, depot_container());
    let kind = r.block_entity_type("depot").blocks(&["depot"]).build();
    if let Err(error) = r.block_entity_part(&kind, DepotPart) {
        context.refuse(&format!(
            "create_reborn: the depot block entity part was refused: {error}"
        ));
    }
}

/// The depot's container: one stack reachable from every face; automation may
/// both insert and take it (a stationary belt element, jar ponder text_1).
fn depot_container() -> ModContainer {
    ModContainer {
        slots: DEPOT_SLOTS,
        faces: std::array::from_fn(|_| vec![DEPOT_SLOT]),
        inputs: vec![DEPOT_SLOT],
        outputs: vec![DEPOT_SLOT],
        menu: None,
    }
}

/// A right click on the depot: a held stack goes into its single slot (as much
/// as fits, merging with the same item), an empty hand takes the stack back.
/// Jar ponder `create.ponder.depot.text_2`: "Right-Click to manually place or
/// remove Items from it".
pub fn click_depot(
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
        return take_output(host, entity, event, DEPOT_SLOT, DEPOT_SLOTS);
    };
    let incoming = entry_of(held, &*host);
    let limit = host.max_stack_size(held.item()).unwrap_or(64).min(64);
    let hand = ItemPlace::PlayerHand {
        player: click.player,
        hand: click.hand,
    };
    host.transaction(|host, tx| -> Result<bool, ()> {
        let current = entity
            .item_slot(&*host, DEPOT_SLOT as u32)
            .map_err(|_| ())?
            .map(|stack| entry_of(&stack, &*host));
        let mut slot = current;
        let leftover = runtime::depot_insert(&mut slot, Some(&incoming), limit);
        let count = held.count() - leftover.map_or(0, |(_, n)| n);
        if count == 0 {
            return Ok(false);
        }
        let taken = hand.extract(&mut *host, tx, &ItemResource::of(held), count);
        if taken != count {
            return Err(());
        }
        let after = stack_of(slot.as_ref(), host);
        entity
            .set_item_slot(&mut *host, tx, DEPOT_SLOT as u32, after)
            .map_err(|_| ())?;
        let _ = entity.set_changed(&mut *host);
        Ok(true)
    })
    .unwrap_or(false)
}

/// The depot block entity: it owns the single container slot.
struct DepotPart;

#[mod_api::horizon_part]
impl BlockPart for DepotPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for DepotPart {
    /// The block's template carries no vanilla block entity, so this
    /// declaration is what makes the game create ours (an empty compound).
    fn block_entity(
        &self,
        _level: LevelSide,
        _event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        Some(Compound::new())
    }
}

/// The weighted ejector's single held stack slot.
const EJECTOR_SLOT: usize = 0;
const EJECTOR_SLOTS: usize = 1;
/// Saved compound keys for the charge and post-ejection cooldown.
const EJECTOR_CHARGE: &str = "Charge";
const EJECTOR_COOLDOWN: &str = "Cooldown";

/// Declares the block entity type and container of
/// `create_reborn:weighted_ejector` and attaches the part.
pub fn register_weighted_ejector(r: &mut dyn Registrar, context: &RegistrationContext) {
    let block = r.block_key(crate::WEIGHTED_EJECTOR);
    r.block_container(&block, ejector_container());
    let kind = r
        .block_entity_type("weighted_ejector")
        .blocks(&["weighted_ejector"])
        .build();
    if let Err(error) = r.block_entity_part(&kind, WeightedEjectorPart) {
        context.refuse(&format!(
            "create_reborn: the weighted ejector block entity part was refused: {error}"
        ));
    }
}

/// The ejector's container: one stack inserted from any face (or by hand);
/// there are no output slots so automation cannot take the held stack back
/// without the ejector launching it.
fn ejector_container() -> ModContainer {
    ModContainer {
        slots: EJECTOR_SLOTS,
        faces: std::array::from_fn(|_| vec![EJECTOR_SLOT]),
        inputs: vec![EJECTOR_SLOT],
        outputs: Vec::new(),
        menu: None,
    }
}

/// A right click on the ejector: a held stack goes into its single slot, an
/// empty hand takes it back (jar ponder text_7: "Items placed on the ejector
/// cause it to trigger").
pub fn click_weighted_ejector(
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
        return take_output(host, entity, event, EJECTOR_SLOT, EJECTOR_SLOTS);
    };
    let incoming = entry_of(held, &*host);
    let limit = host.max_stack_size(held.item()).unwrap_or(64).min(64);
    let hand = ItemPlace::PlayerHand {
        player: click.player,
        hand: click.hand,
    };
    host.transaction(|host, tx| -> Result<bool, ()> {
        let current = entity
            .item_slot(&*host, EJECTOR_SLOT as u32)
            .map_err(|_| ())?
            .map(|stack| entry_of(&stack, &*host));
        let mut slot = current;
        let leftover = runtime::depot_insert(&mut slot, Some(&incoming), limit);
        let count = held.count() - leftover.map_or(0, |(_, n)| n);
        if count == 0 {
            return Ok(false);
        }
        let taken = hand.extract(&mut *host, tx, &ItemResource::of(held), count);
        if taken != count {
            return Err(());
        }
        let after = stack_of(slot.as_ref(), host);
        entity
            .set_item_slot(&mut *host, tx, EJECTOR_SLOT as u32, after)
            .map_err(|_| ())?;
        let _ = entity.set_changed(&mut *host);
        Ok(true)
    })
    .unwrap_or(false)
}

/// The ejector's saved state: charge and cooldown from its compound.
fn read_ejector_state(saved: &Tag) -> runtime::WeightedEjectorState {
    let mut state = runtime::WeightedEjectorState::default();
    if let Some(Tag::Int(charge)) = saved.get(EJECTOR_CHARGE) {
        state.charge = i64::from(*charge).max(0);
    }
    if let Some(Tag::Int(cooldown)) = saved.get(EJECTOR_COOLDOWN) {
        state.cooldown = i64::from(*cooldown).max(0);
    }
    state
}

/// Writes the ejector's saved charge and cooldown back to its compound.
fn write_ejector_state(saved: &mut Tag, state: &runtime::WeightedEjectorState) {
    if let Tag::Compound(map) = saved {
        map.insert(EJECTOR_CHARGE.into(), Tag::Int(state.charge as i32));
        map.insert(EJECTOR_COOLDOWN.into(), Tag::Int(state.cooldown as i32));
    }
}

/// `/crb ejector <x> <y> <z>`: the live charge and cooldown and held stack.
pub fn ejector_readout(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
) -> Option<String> {
    let text = level
        .block_state(&*host, pos)
        .and_then(|state| host.block_state_string(state))?;
    if crate::block_name(&text) != crate::WEIGHTED_EJECTOR {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let saved = Tag::Compound(entity.data(&*host).unwrap_or_default());
    let state = read_ejector_state(&saved);
    let item = entity
        .item_slot(&*host, EJECTOR_SLOT as u32)
        .ok()
        .flatten()
        .map_or("empty".to_owned(), |stack| stack.item().id(&*host));
    let at = format!("{} {} {}", pos[0], pos[1], pos[2]);
    Some(format!(
        "crb_ejector create_reborn:weighted_ejector at {at} charge={} cooldown={} item={item}",
        state.charge, state.cooldown
    ))
}

/// The weighted ejector block entity: it charges from rotational force and
/// launches its held stack as an item entity to the block in front (jar ponder
/// text_5: "If no valid Target was selected, it will simply target the block
/// directly in front").
struct WeightedEjectorPart;

#[mod_api::horizon_part]
impl BlockPart for WeightedEjectorPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for WeightedEjectorPart {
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
        if event.entity.items.len() != EJECTOR_SLOTS {
            event.entity.items.resize(EJECTOR_SLOTS, None);
        }
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        let Some(own_state) = level.block_state(&*host, pos) else {
            return;
        };
        let Some(own_text) = host.block_state_string(own_state) else {
            return;
        };
        let Some(live) = crate::parse_state(&own_text) else {
            return;
        };
        let rotating = !live.speed.is_empty() && live.speed != "stop";
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let mut state = read_ejector_state(&saved);
        let before = state.clone();
        let tick =
            runtime::tick_weighted_ejector(&mut state, rotating, event.entity.items[0].is_some());
        if tick == runtime::EjectorTick::Eject
            && let Some(step) = facing_step(facing_of(&own_text))
            && let Some(stack) = event.entity.items[EJECTOR_SLOT].take()
        {
            let target = [pos[0] + step[0], pos[1] + step[1], pos[2] + step[2]];
            // Launch into the target cell with a short forward toss (no
            // bounce into the next chunk; the item comes to rest in or just
            // ahead of the cell directly in front). A 40-tick pickup delay is
            // the engine's own player-toss delay, so the launched stack is not
            // grabbed straight back out of the air.
            let motion = [f64::from(step[0]) * 0.03, 0.05, f64::from(step[2]) * 0.03];
            let _ = level.spawn_item_with_motion(
                host,
                f64::from(target[0]) + 0.5,
                f64::from(target[1]) + 0.65,
                f64::from(target[2]) + 0.5,
                stack,
                motion,
                40,
            );
        }
        let changed = state != before || tick == runtime::EjectorTick::Eject;
        if changed {
            write_ejector_state(&mut saved, &state);
        }
        if let Tag::Compound(nbt) = saved {
            event.entity.nbt = nbt;
        }
        if !changed {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }
}
