//! The deployer's carried item applications.
//!
//! Derived from `create-1.21.1-6.0.10.jar` data files only: its
//! `data/create/recipe/item_application/` recipes, plus the encasing of
//! kinetic blocks that upstream performs in code (the encased cogwheels and
//! shafts ship no recipe file). Concrete ids only: this port declares no
//! tags, so each jar tag is represented by one concrete vanilla member as a
//! recorded substitute. Derivation: `ports/_shared/evidence/create_reborn/
//! gate-deployer.log`.
use super::Axis;

/// What one item application turns its target into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    /// The target becomes one plain block state (the jar's casing recipes).
    Plain(&'static str),
    /// The target is a kinetic block encased by a casing: same axis and
    /// speed class; `shafts` when the result declares `bottom_shaft`/
    /// `top_shaft` (the cogwheel-shaped encased blocks).
    Encased { block: &'static str, shafts: bool },
}

/// Every carried application: the target block id, the held item id and the
/// result.
pub const APPLICATIONS: &[(&str, &str, Applied)] = &[
    // The jar's item_application recipes: andesite alloy on a stripped log or
    // wood makes andesite casing (`c:stripped_logs`/`c:stripped_woods` in the
    // jar; one concrete member of each is this port's recorded substitute).
    (
        "minecraft:stripped_oak_log",
        "create_reborn:andesite_alloy",
        Applied::Plain("create_reborn:andesite_casing"),
    ),
    (
        "minecraft:stripped_oak_wood",
        "create_reborn:andesite_alloy",
        Applied::Plain("create_reborn:andesite_casing"),
    ),
    // Encasing, upstream code-side (a casing applied to a kinetic block).
    (
        "create_reborn:cogwheel",
        "create_reborn:andesite_casing",
        Applied::Encased {
            block: "create_reborn:andesite_encased_cogwheel",
            shafts: true,
        },
    ),
    (
        "create_reborn:cogwheel",
        "create_reborn:brass_casing",
        Applied::Encased {
            block: "create_reborn:brass_encased_cogwheel",
            shafts: true,
        },
    ),
    (
        "create_reborn:large_cogwheel",
        "create_reborn:andesite_casing",
        Applied::Encased {
            block: "create_reborn:andesite_encased_large_cogwheel",
            shafts: true,
        },
    ),
    (
        "create_reborn:large_cogwheel",
        "create_reborn:brass_casing",
        Applied::Encased {
            block: "create_reborn:brass_encased_large_cogwheel",
            shafts: true,
        },
    ),
    (
        "create_reborn:shaft",
        "create_reborn:andesite_casing",
        Applied::Encased {
            block: "create_reborn:andesite_encased_shaft",
            shafts: false,
        },
    ),
    (
        "create_reborn:shaft",
        "create_reborn:brass_casing",
        Applied::Encased {
            block: "create_reborn:brass_encased_shaft",
            shafts: false,
        },
    ),
];

/// The application `held` performs on `target`, if one is carried.
#[must_use]
pub fn application_for(target: &str, held: &str) -> Option<Applied> {
    APPLICATIONS
        .iter()
        .find(|(carried_target, carried_held, _)| {
            *carried_target == target && *carried_held == held
        })
        .map(|(_, _, applied)| *applied)
}

/// The exact block-state text `applied` produces on a target turning on `axis`
/// at speed class `speed`: encasing keeps both, a plain result has no
/// properties of its own.
#[must_use]
pub fn applied_state(applied: Applied, axis: Axis, speed: &str) -> String {
    let axis = match axis {
        Axis::X => "x",
        Axis::Y => "y",
        Axis::Z => "z",
    };
    let speed = if speed.is_empty() { "stop" } else { speed };
    match applied {
        Applied::Plain(id) => id.to_owned(),
        Applied::Encased {
            block,
            shafts: true,
        } => {
            format!("{block}[axis={axis},bottom_shaft=false,speed={speed},top_shaft=false]")
        }
        Applied::Encased {
            block,
            shafts: false,
        } => format!("{block}[axis={axis},speed={speed}]"),
    }
}
