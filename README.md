# Create Reborn (Horizon)

Clean-room Rust port of the Create kinetic core under the new registry id
`create_reborn`. The kinetic solver (`src/runtime.rs`) handles motors, shafts,
cogwheel meshes and ratios, belts, water wheels, the clutch/gearshift/gearbox
transforms, encased variants (shafts, large cogwheels and the andesite/brass
cogwheels), chain drives, the sequenced gearshift, the
speedometer/stressometer gauges, the hand crank (a player-driven source:
each right-click turns it for a short window, and the window's expiry drains
the network), the millstone (a terminal machine: a cogwheel meshes it from
the side, and its block entity grinds while it turns), the encased fan (a
terminal driven from the back: its airflow pushes entities along its facing
and processes items through a catalyst block - water washes, fire smokes,
lava blasts, soul fire haunts - carrying 17 jar recipes) and the mechanical
saw (a terminal driven from the back like the fan, whose block entity cuts
carried cutting recipes into its output slots) and the mechanical press (a
terminal driven from the back whose block entity forms carried pressing
recipes: dirt-family blocks and grass into a dirt path, sugar cane into
paper) and the crushing wheel (a terminal driven along its axis whose block
entity crushes carried crushing recipes at each recipe's own processing time:
23 carried vanilla inputs, e.g. gravel into sand at 250 ticks, blaze rods
into 3 blaze powder, amethyst blocks into 3 shards) and the basin (a terminal
driven from the back whose block entity mixes carried mixing recipes from its
multi-input container: the jar's andesite_alloy is the one carried item-mixing
row, andesite + iron nugget into andesite alloy; its fluid half is a declared
one-bucket tank that a water bucket fills and the jar's mud_by_mixing drinks,
dirt + 250 mB water into mud; a driven press two cells above turns it into a
compactor, matching the jar's compacting table - 4 carried rows, e.g. 2 flint +
calcite + 100 mB lava into diorite and 9 snow blocks into ice - against the same
tank; and a heat source beside it - a vanilla member of the jar's own
passive_boiler_heaters tag, the magma block in game - turns on the jar's heated
mixing rows, 1 carried row: cobblestone melts into 50 mB lava in the tank, while
an unheated basin keeps its cobblestone). The `create_reborn:mechanical_mixer`
is the block upstream pairs with the basin: driven from above along its axis it
runs the basin's mixing table even though the basin itself is not driven, and
an undriven mixer leaves the same basin idle (the jar's ponder: "With a Mixer
and Basin, some Crafting Recipes can be automated"), and its recipe is the jar's
own one consuming the `create_reborn:whisk` (the whisk itself is the jar's
" C "/"SCS"/"SSS" shape, its `c:plates/iron` tag substituted with iron ingots).
The `create_reborn:blaze_burner` is the
real heat source the jar's ponder names: feed it an ordinary furnace fuel and it
burns at the `heated` level, feed it a `create_reborn:blaze_cake` (the jar's own
superheated fuel) and it burns `superheated`, and each carried basin recipe asks
its exact level - so the superheated lava row runs only under a blaze cake. A
`/crb burner` readout prints its fuel, remaining ticks and level. A gauge reads the
network it hangs on; the stressometer reports
the network's summed source capacity through `/crb stress`, with port-defined
capacity constants. The glue writes the `speed` block state each tick pass and
answers `/crb speed` / `/crb stress` / `/crb basin`.

Content includes the standalone items `create_reborn:andesite_alloy`,
`create_reborn:electron_tube`, `create_reborn:whisk`,
`create_reborn:vertical_gearbox`,
`create_reborn:blaze_cake` and `create_reborn:wrench` with their
crafting recipes, the clutch/gearshift/gearbox and hand-crank crafting recipes
(each crafted block is placed and its behaviour re-asserted in the harness),
the gearbox <-> vertical_gearbox conversion recipes, the andesite/brass
encased cogwheels (their loot returns a plain cogwheel, as upstream's table
says; they have no crafting recipe - upstream applies a casing to a cogwheel),
the metal girder (a structural lattice block) with its encased shaft (a shaft
inside the girder, applied by clicking a shaft with a girder; its jar loot
returns one girder and one shaft), the 3x3
`create_reborn:large_water_wheel` multi-block (frame auto-placed as
`create_reborn:water_wheel_structure`) that seeds rotation at half the small
wheel's speed beside flowing water, the first machine,
`create_reborn:millstone`: a block entity with its own input/output
inventory (declared container), meshed from the side by a cogwheel and
grinding 42 carried milling recipes while it turns - insert at the top by
right-click, take the result by right-click, automation may reach the slots,
and the `create_reborn:encased_fan`: a terminal driven from the back whose
airflow pushes entities along its facing and, through a catalyst block in that
airflow, transforms items with the port's carried fan-processing table
(17 recipes; the first catalyst along the air wins), and the
`create_reborn:mechanical_saw`: a terminal driven from the back whose block
entity cuts carried cutting recipes from its input into its output slots
(2 carried: bamboo planks to bamboo mosaic, andesite alloy to 6 shafts), the
`create_reborn:mechanical_drill`: a terminal driven from the back whose block
entity breaks the block it faces and collects its drops into its output
container (the jar ships no drilling recipe type - the drill breaks what it
faces), and
the `create_reborn:mechanical_press`: a terminal driven from the back whose
block entity forms carried pressing recipes (7 carried inputs from the jar's
`create:pressing` table: the dirt family and grass into a dirt path, sugar
cane into paper). The
`create_reborn:deployer` is the application surface: a terminal driven from
the back that applies the item in its hand to the block two cells in front -
the jar's item_application recipes (andesite alloy on a stripped log makes
andesite casing) and the encasing rules (a casing turns a cogwheel, shaft or
large cogwheel into its encased variant, keeping axis and speed class). Its
right-click imitation also places a held block item into an air cell and uses
the held item on the target (a tool such as an axe on a log, or a block
activation such as a lever); the left-click harvest mode, selected by
`/crb deployer mode`, breaks the target with the held item as the tool and
attacks a mob in that cell first (the ponder's "and Attack Mobs", one fixed
hit of damage). Its filter slot (`/crb deployer filter` copies the held stack,
an empty hand clears it) narrows a set filter to a matching hand: only a
matching item is used, only a matching one may be inserted, and a matching one
is refused when a hopper tries to extract it (only non-matching items leave,
the ponder's extraction half). A non-matching hand is pushed into the deployer's
overflow instead of waiting, automation can extract the overflow (the jar's
excess-items hint), and the deployer does not activate while it is full. A
deployer beside a powered redstone source waits too (upstream's
`redstoneLocked`): it keeps its hand and its cycle until the signal is gone,
and `/crb deployer` prints `powered=true|false`. A right-click with the
`create_reborn:wrench` flips its click mode between `use` and `harvest`
(the ponder's wrench line; `/crb deployer mode` stays as the command aid).
All assets are generated by `tools/gen_assets.py` (zero jar-derived bytes).
See `notes.md`, `CONTENT.md` and `RECEIPT.md`.
