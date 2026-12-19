# Local changes to NVForever for New Vegas Uncut Forever

Base: upstream `main` at `35e88d78f` (2026-12-18, version 0.10.0). Changes 1 to 7 were
made on `fed199e` (2026-12-11) and changes 8 to 33 on `82dd533` (2026-12-13, the nightly,
version 0.9.2); both were moved over (see "Moved to the nightly" and "Moved to 0.10.0"
below). Change 34 was made on `055c39e` (2026-12-16) and changes 35 to 40 on `35e88d78f`.

Each change gets a number and four things: what was changed (with the file and function),
why, the evidence (tagged `[documented]`, `[observed]` or `[hypothesis]`, as the charter
asks), and how it was checked. What was tried and taken back out is written down too.
Sources are the game data, the run logs and NVForever's own notes only: no extender or
plugin source code.

The number is the one used in [CODE-MODS.md](CODE-MODS.md)'s last column.

## Changes

### 1. More than 255 plugins: the tail shares FormID slots

**What.** The load order keeps up to 4096 plugins instead of dropping everything past the
255th. Up to 255 plugins nothing changes: a plugin's forms take its load-order index as
their top byte. Past that, the plugins from the 254th on (`first_packed`, 253 counted from
0) share slot 0xFD (more slots below it, up to eight, only for a tail of over 16 million
new records). Each of those plugins' own new records gets a FormID there in load order and
then file order, from object ID 0x000800; overrides of a master's records keep the master's
FormID, as before. Slot 0xFE stays the engine's (clones, compiled forms, lambdas, code-mod
forms, the save's gone slot) and 0xFF the forms made in play.

- `crates/fnv-esm/src/slots.rs` (new): `SlotPlan`: which slot and object ID each plugin's
  record takes (`global`, `to_global`), which plugin a global FormID belongs to (`owner`),
  and the runs a save records (`runs`).
- `crates/fnv-esm/src/loadorder.rs`: `LoadOrder::new` builds the plan; `to_global` and
  `to_local` go through it; `loadable` keeps up to `MAX_PLUGINS`; plugin indices are `u16`;
  `slot_plan` gives the plan before a load order is built.
- `crates/fnv-game/src/data.rs`: `GameData::slots`; `form_owner`, `plugin_of_form`,
  `plugin_position`, `form_in_plugin`, `form_in_mod`, `source_mod_index`,
  `form_is_of_mod_index`, `mod_index_of_position` / `position_of_mod_index`. A packed
  plugin's mod index, as scripts see it, is `0x100` plus its place
  (`PACKED_MOD_INDEX_BASE`).
- Script functions that take or give a mod index or a plugin's FormID go through those
  instead of the top byte: GetModIndex, GetSourceModIndex, BuildRef, GetFormFromMod,
  RefToString, GetSelfModIndex, GetFormOverrideIndex, GetLoadedTypeArray's plugin filter,
  `SplitStringToRef`, kNVSE animation folders, SUP's form strings and log, JSON form
  strings (`mod_files.rs`), the HUD bar, Sound Extender, JIP CCC's mod-index global, sorting
  icon rules (`ysi_filename.rs`), dialogue voice file paths (`fnv-voice`). Files:
  `fnv-script/src/vm.rs`, `vm/jip.rs`, `fnv-game/src/game.rs`, `nvse_*.rs`, `mod_files.rs`,
  `ui_hudbar.rs`, `sound_extender.rs`, `jip_ccc.rs`, `ysi_filename.rs`, `itr_cover.rs`,
  `fnv-voice/src/index.rs`, `coverage.rs`. Since 0.10.0 also kNVSE's folders by plugin and
  form, new upstream (`nvse_anim_folders::form_folders`, #8075; see "Moved to 0.10.0").
- Saves: `fnv_save::SaveHeader::packed` lists the packed plugins and their runs (written only
  when there are any); `PluginRemap` turns a saved shared-slot FormID into its plugin and
  object ID and then into the current FormID, so a save survives a changed load order.
  Original-game saves and co-saves converted into a packing load order go the same way
  (`fos_convert.rs`, `ext_save.rs`). Engine: `nvf-play/src/save.rs` (`packed_list`,
  `read_for_load_packed`), `save/death_recovery.rs`, `nvforever/src/main.rs`, `split.rs`.
- The launcher's Mods page shows `FD` for a packed plugin instead of "past the 255th".

**Why.** The list's profile has 344 plugins on; upstream loads the first 255 and drops the
rest, and with them their dependents.

**Evidence.**

- [observed] The MO2 profile `NVU-F` has 344 plugins on; 343 can load
  (`RideableCreatureFO3.esp` needs `Fallout3.esm`, which is not installed).
- [observed] Upstream at `fed199e` dropped 89 of them: 86 past the 255th, then
  `RideableCreatureFO3.esp`, and `NeutralWeathers.esp` and
  `DNW-SierraMadreGrandEntrancePatch.esp` for their master `DNWeathers.esp`, which was
  past the 255th. Among those dropped: ClimbingNV, Universal Item Sorter, Vanilla UI Plus,
  Wakey-Wakey, Working Vending Machines Animated, SPECIALReassignment, Unarmed And Melee
  Revolution. Scripts of the plugins that stayed then named forms of the dropped ones, which
  read as functions "not working".
- [observed] The `plugins.txt` the load-order tool wrote for NVForever put
  `The Mod Configuration Menu.esp` past the 255th, so it was dropped and every MCM-using
  mod showed "Required mod files missing! The Mod Configuration Menu.esp". In the profile's
  own order it is 81st (index 80).
- [observed] With 343 plugins the tail from index 253 is 90 plugins: 25 add no record of
  their own, the others 1,483 new records together, none of them dialogue (INFO, DIAL).
- [documented] A FormID's first two hex digits are its plugin's place in the load order,
  "up to 255 data files" (GECK wiki, FormID). Past 255 the original has nothing to copy:
  how the tail shares a slot, the 0x000800 start, the `0x100` mod indices and the 4096 cap
  are [hypothesis: our choice].

**Known limits.**

- JIP's calling-mod check (`nvse_jip10.rs`) compares top bytes: for scripts of packed
  plugins it cannot tell them apart.
- `NVF_PLAY_TEST_START_FOS` (a test aid) and some reports and tools
  (`coverage.rs`, `coop*.rs`, `reports/`, `table_spots.rs`, `pilot.rs`) still name a form's
  plugin by its top byte: for a packed plugin's form they name the plugin at index 253 or
  later.
- `disarmed_weapon` (`fnv-sim/src/forms.rs`) prefers a weapon "from the projectile's own
  plugin" by top byte: packed plugins count as one plugin there.
- A save made with packing records the runs; an upstream build ignores them and may
  misplace the packed plugins' forms.

**Checked.**

- `cargo test --release --locked -p fnv-esm`: the slot plan (identity up to 255, packing,
  a tail too big for one slot, owner and runs) and `loadable` keeping more than 255.
- `cargo test --release --locked -p fnv-save`: `shared_slot_form_ids_follow_their_plugin_and_record`
  (a packed plugin gone, one renumbered, one newly packed, one past index 255 moved).
- `cargo check --workspace --all-targets --release --locked`, and the same in `engine/`.

**Tried and taken back.** Writing the runs into each `PluginEntry` of a save: every test that
builds a plugin list would have needed changing, so they went into the header instead.
Trimming the list to 255 plugins was not tried: the list is the point.

## Script units that kept their bytes, and calls that read nothing

The engine runs a mod's script unit from its source when its bytes call an extender
(`fnv_game::source_compile`). When the source does not compile the unit keeps its bytes,
and then none of its extender calls can run: NVForever has no table of the opcodes the
extenders gave out. `fnvtool ext report` over the list's 343 plugins found 1,804 such
units: 1,798 compiled and 6 kept their bytes. Changes 2 to 5 are those 6. Changes 6 and 7
are calls that compiled but read nothing at run time: functions the catalogue lacked and
enumeration names the compiler did not know.

Changes 4 and 5, and change 7's variables, apply only to a mod's source compiled by the
engine (`Seed::unknown_calls`); their tests check that the editor-parity compile still
refuses what it refused. Changes 2 and 3 apply to lines read with the extender's grammar,
and change 7's three names everywhere: the shipped masters use neither, so their compile,
which the parity lab compares with their bytes, is unchanged.

### 2. A comma after a function's name on a `set` line

**What.** `crates/fnv-script/src/compile/gen/x.rs`, `xargs`: a comma right after a
function's name is read as the separator before its first argument on a `set` line too,
not only when the first parameter is required.

**Why.** Universal Item Sorter.esp's unit `SCPT 0xFD0009B1` (this load order's FormID)
stopped at line 27 with "syntax: unexpected ,".

**Evidence.** [observed] Universal Item Sorter.esp 1.2.5 calls GetWeaponSkill with a comma
after its name on a `set` line, and ships compiled bytes for that unit, so the editor with
xNVSE accepted it. A `set` line holds no list, so the comma cannot end one, which is the
case upstream's rule guards (`ar_List GetActiveFactions, 2`).

**Checked.** `fnv-script` `a_comma_may_follow_a_functions_name` gained the `set` case.

### 3. `TestExpr` declaring a variable without parentheses

**What.** `crates/fnv-script/src/compile/parse.rs` (`is_test_expr`; a `TestExpr` line's
inline declarations are taken out like an `if` line's) and `gen.rs` (`x_call_line`, the
statement's declarations).

**Why.** SD_RadiantInfinium.esp's unit `SCPT 0x8E007C42` stopped at line 12 with a syntax
error.

**Evidence.** [documented] TestExpr's one parameter is any line (the wiki page's
`AnyLine`, in the catalogue); an extender line may declare a variable inline (GECK wiki,
Inline variable declaration). [observed] SD_RadiantInfinium.esp ships a `TestExpr` line
that declares an array variable without parentheses, with compiled bytes, in a function
its radiant quests call.

**Checked.** `fnv-script` `a_testexpr_line_may_declare_without_parentheses` (with and
without parentheses).

### 4. A record renamed after its script was compiled

**What.** `crates/fnv-script/src/compile/mod.rs` (`compile` runs a second pass,
`stale_aliases`) and `gen.rs` (`unclaimed_reference`, `alias_stale`). When a mod's source
names things nothing has, and as many forms of the unit's own reference list (SCRO) were
taken by no name, the names in order of first use are given those forms in list order,
and the unit is compiled again. The second pass is kept only when it has fewer errors.
Each pairing is a `stale_name` warning.

**Why.** Two units of DMT _Dead Money Tweaks_.esm (`SCPT 0x0E028C45` line 14 and
`SCPT 0x0E03644C` line 7) stopped on names no plugin has.

**Evidence.** [observed] DMT 12.09: the two names (an `sDM…` perk and quest) exist in no
plugin of the list; the units' reference lists hold a PERK and a QUST that the esm now gives
other Editor IDs. The editor adds a form to the list the first time the source names it
and keeps the source as written, and the original game runs the bytes, which name the
FormID. [hypothesis] The pairing by order: it holds when exactly as many names as unclaimed
forms are left, which is all the second pass accepts.

**Known limits.** Plain identifiers only; nothing is paired when the counts differ.

**Checked.** `fnv-script` `a_renamed_record_is_found_by_the_units_reference_list` (also: not
when the counts differ, not in the editor-parity compile).

### 5. A `set` of a variable the target's script no longer has

**What.** `crates/fnv-script/src/compile/gen.rs` (`gone_remote_variable`): a plain `set` of
`Head.var`, where `Head` runs a script with no such variable, is left out with a
`set_of_a_gone_variable_left_out` warning, and the rest of the unit compiles.

**Why.** Two units kept their bytes: Another-Kick-in-the-Head.esm `SCPT 0x1A0070D5` line 8
(`RobarDreamCompanionQuest.rLocation`) and ClaimtheMojaveFPGE.esp `SCPT 0x5500149B` line 98
(`AEndingVariableQuest.ChoicemakerRiot`). The same rule also lets the Script Runner file
`gr_p20voraciousreader.txt` compile (`NVDLC04GenericPerkQUEST.VRcountdown`); upstream
refuses the whole file.

**Evidence.** [observed] ClaimtheMojaveFPGE.esp 2.03 sets a Functional Post Game Ending
quest variable that the quest's 26 variables no longer include; Another Kick in the Head
sets a variable of its own quest's script that it no longer declares. [decision: NVU-F]
The editor compiled the line when the variable existed, and the bytes name it by number;
[hypothesis] the original then writes whichever variable now has that number, or nothing.
Leaving the one line out costs less than refusing it, which costs the whole unit its
extender calls.

**Known limits.** A `set` whose value calls an extender function still keeps the unit's
bytes (upstream's `an_unresolved_set_destination_is_reported_as_a_variable_even_with_an_extender_rhs`
is unchanged); no unit of this list needs that.

**Checked.** `fnv-script` `a_set_of_a_variable_the_quests_script_no_longer_has_is_left_out`.
Upstream's `fnv-game` test `source_metadata::stale_or_nonvisible_remote_names_keep_the_original_bytes`
asserts the opposite and was replaced by `stale_or_nonvisible_remote_names_leave_the_set_out`
(the same four cases; each now compiles with the `set` left out).

**Tried and taken back.** Keeping upstream's rule: the two units then run none of their
extender calls.

### 6. The VATS area functions Back/Front and TargetVisible, from scripts

**What.** `crates/fnv-game/src/vats.rs`: `Side`, the eight names (`AREA_QUERIES`,
`area_query`), `side_axis`, `qualified_eye`, `script_area` by side, and
`script_target_visible`; `nvse_gaps.rs` dispatches all eight by name. Six catalogue rows,
`GetVATSBackAreaFree`, `GetVATSFrontAreaFree` and `GetVATS{Right,Left,Back,Front}TargetVisible`
(one optional reference), in `tools/capture/script_functions.py` and in the
`schemas/script/functions.json` it generates. The generator reads the GECK wiki, which
answered 403 here, so it was not run again: the six rows were put in the file by hand, in
the generator's form and order.

**Why.** Two scripts called functions the engine did not have, which read 0:
ClimbingNV.esp's `aaaClimbScript` tests `GetVATSFrontAreaFree` twice, its check for a wall
in front of the player; Another-Kick-in-the-Head.esm's `AKHDreamAndersSunnyScript` waits for
`GetVATSFrontTargetVisible` before its NPC starts a conversation, so the conversation never
started.

**Evidence.**

- [documented] Condition functions 518 to 521 are GetVATSRight/Left/Back/FrontAreaFree and
  525 to 528 GetVATSRight/Left/Back/FrontTargetVisible, each with a reference parameter
  (xEdit `wbDefinitionsFNV.pas`, already cited by upstream in `vats.rs`).
- [observed] The original editor compiled both calls: ClimbingNV.esp's compiled data holds
  opcode 0x1209 (0x1000 + 521) twice and Another-Kick-in-the-Head.esm's 0x1210
  (0x1000 + 528) once, one per call in their source.
- [observed] They are the only callers of the eight names in the list: the 343 plugins'
  source and the active mods' loose script files.
- [design] Back/Front cast from the eye like upstream's Left/Right, along the heading
  (front `(sin h, cos h)`, back its opposite). TargetVisible gives the eye-to-eye distance
  when the target stands within 45° of that side's axis, no farther than 1024 units, and the
  static-world cast between the eyes meets nothing before it; otherwise 0.
- [hypothesis] What the original measures for scripts. Nothing documents it.

**Known limits.** No opcode is recorded, as upstream's Left/Right rows: a unit that ran from
its bytes and called one would still not run it (no unit in this list). The kill camera's
CPTH conditions keep upstream's CameraRoom.

**Checked.** `fnv-game` `nvu_vats_sides` (3 tests: front/back follow the heading, the
side wedge and line of sight, no target/reach/non-actor) and upstream's `em_clearance`;
`nvf-play`'s physics clearance tests; the console census
(`named_area_source_queries_are_handled_but_unknown_vanilla_names_are_not` and its 33/90
pin) are unchanged.

### 7. Enumeration names no master compiles, and variables as actor values

**What.**

- `crates/fnv-script/data/encodings.json`: `anim_group` 11 `DodgeForward` and 16
  `TurnRight`, `form_type` 28 `Door`, with their source in the file's note.
- `crates/fnv-script/src/compile/gen.rs` (`actor_value_variable`, `passes_av_variable`)
  and `gen/x.rs` (`xarg`): a variable of the script where an actor value's name goes is
  read for its value, and a vanilla `if`, `set` or call line that passes one takes the
  extender's grammar to do it. The functions already take a number as the code
  (`Args::code`).

**Why.** Six plugins' units compiled with "unknown enum name", so those calls looked for
a code nothing has and found nothing: Uncut Locked Door Sound.esm (`GetIsObjectType Door`),
RC-MalcolmMoleRat.esp and IllyismRideableCreaturesNV.esp (`PlayGroup TurnRight`), Working
Vending Machines Animated.esp (`PlayGroup DodgeForward`), Legendary NPCs and Weapons -
Updt.esp and Vanilla UI Plus.esp (an int variable given to GetActorValue,
GetPermanentActorValue and DamageActorValue).

**Evidence.**

- [observed] The encodings table holds only codes the shipped masters' compiled scripts
  use. These mods' compiled data, decoded and lined up with their source (`fnvtool script
  decompile`), gives DodgeForward 11, TurnRight 16 (after the masters' TurnLeft 15) and Door
  28 (beside the masters' Container 27). The table already took GetIsAlignment's codes from
  mods' compiled data the same way.
- [observed] Where Vanilla UI Plus.esp and Legendary NPCs pass a variable, the original
  editor with xNVSE wrote 2049 or 2050 and then a reference to that local variable in place
  of the code: the original reads the variable for the code.

**Known limits.** Variables only where an actor value goes (the only kind observed), and a
vanilla line switches grammar only when the function's first parameter is the actor value.

**Checked.** `fnv-script` `a_variable_where_an_actor_value_goes_is_read_for_its_code` and
`names_no_master_compiles_take_the_codes_mods_were_compiled_with`.

### 8. A recipe menu a script opens from the Pip-Boy

**What.** `engine/nvf-play/src/crafting.rs` (`scripts_open`): when a script asks for the
recipe menu while the Pip-Boy's inventory is open and the game's menu has become the recipe
menu (1077), the inventory closes (its menu roots go, `Game::engine_menu_closed` for it) and
the recipe menu opens in the same frame over the same menu state. The Pip-Boy goes down
after its inventory, as `pipboy::follow_menu` has it. `engine/nvf-play/src/menu.rs`:
`MenuRoot` is `pub(crate)` for it.

**Why.** Psyker.esp's Psionic Research item (an aid item; its effect's
`PsykerPsionicResearchEffectScript` calls ShowRecipeMenu in its ScriptEffectStart block)
opened a blank menu. `scripts_open` opened a script's recipe menu only while playing or in
a conversation, so the request waited behind the Pip-Boy; the game's menu was already 1077,
so the tiles built an empty RecipeMenu; closing the Pip-Boy then dropped the request
(`Game::drop_menu_requests`, #6144), and no recipe menu ever opened. Any item that opens
its own crafting menu when used from the Pip-Boy (portable workbenches, research items) did
the same.

**Evidence.**

- [observed] The owner's run log of 2026-12-12: "the player used
  PsykerPsionicResearchWorkbench", then "menu 1077 open" and "built RecipeMenu", and no
  "recipe menu: open" line from `nvf_play::crafting` after it.
- [hypothesis] In the original game the menu such an item opens takes the Pip-Boy's
  place: the mods are written for it (the research item has no other way to show its
  recipes).

**Known limits.** Only the recipe menu. ShowRepairMenu and ShowBarterMenu from the Pip-Boy
still wait for it to close (no mod in the list was seen to need them).

**Checked.** `nvf-play` `crafting::tests::scripts_open_consumes_same_category_reopen_while_open_and_syncs_recipe_menu`,
extended: an inventory open over the game's menu 1077 gives way, the recipe menu opens, the
state stays the menu's and no request is left.

### 9. A script's small move of the player is made, not dropped

**What.** `engine/nvf-play/src/script.rs` (the travel effects in `run_scripts`) and
`engine/nvf-play/src/phys.rs` (`PhysState::nudge_player`, `nudge_kind`, `Nudge`): a script
move of the player to the place it stands (same cell, under 32 units across and 64 up or
down) was dropped as "where they stand". It is now made at once, with no travel: up or
across, the character goes exactly there (placed in the air, so a step up is not pulled
back to the floor it left); down by more than a unit, it is set on the floor under there
(`place_player`, 64 units down), never into it; under a unit, nothing happens, as before
(VCG00's MoveTo to the new game's start). A door's travel is left as it was.

**Why.** The Climbing mod (no plugin: a Script Runner file, `ln_climbing.txt`, and one
user-defined function, `Climbing\MainLoop.gek`, run every 0.011 s by CallWhilePerSeconds)
raises the player with SetPos Z a few units each call while forward and activate are held
against a wall. Each of those moves was under the 64-unit limit, so every one was dropped
and the player never rose. Jetpack, dash and ledge-grab mods move the player the same way.

**Evidence.**

- [observed] The owner's run log of 2026-12-12: 37 lines "the player is moved to where they
  stand … no travel" in Goodsprings, and the mod's climb sound, which its loop plays only
  after its SetPos, played three times: the loop reached its climb step.
- [hypothesis] The original game applies SetPos at once (`fnv_game`
  `functions/refs.rs` `placed_by_script` says the same for every other reference).

**Known limits.** Not yet played. The move is not tested for walls on the way, as SetPos is
not in the original [hypothesis].

**Checked.** `nvf-play` `phys::nudge_tests::a_climb_step_is_made_exactly_and_a_drop_rests_on_the_floor`.

### 10. Armour with no body slots runs its OnEquip from the inventory

**What.** `engine/nvf-play/src/menu/model.rs` (`MenuModel::apply`, the inventory's equip,
and `Applied::slotless_equipped`), `engine/nvf-play/src/menu.rs` (the command's outcome)
and `engine/nvf-play/src/script.rs` (`Runtime::slotless_equips`, `observe_inventory`): when
the player puts on an armour whose body-slot mask is 0, `fnv_sim` still refuses to wear it,
but the item's OnEquip (and the player's OnActorEquip) runs at the next script run, as for
an item worn. The menu says "Used" and the item stays carried until its script takes it.

**Why.** NV Animated Portable Bed's inventory item is such an armour (BMDT biped flags 0);
its script places the bed and takes the item in its OnEquip block. The sim refuses armour
with a zero mask (upstream, `fnv_sim` `equip_check_inner`), so the click did nothing that a
script could see and the bed never came out (the owner's report, 2026-12-12: a blank menu
and no bed when the item was used from the Pip-Boy).
Portable campfires, workbenches and the like in other mods use the same kind of item.

**Evidence.**

- [observed] NVxAnimatedPortableBed.esp: its item is an ARMO with biped flags 0 and an
  object script with an OnEquip block (record and block names only).
- [observed] Upstream's own rule, from a capture: armour whose mask a script set to 0 with
  SetEquipmentSlotsMask cannot be equipped (`w6d7p2_31_set_equipment_slots_mask_settled`).
  It stays: the item is still not worn.
- [hypothesis] The original runs OnEquip for the player's click on such an item: the mods
  are written for it and work there.

**Known limits.** Only the player's own click in the inventory. A script's EquipItem of such
an item still does nothing, as upstream's capture has it.

**Checked.** `nvf-play` `menu::model::tests::armour_with_no_body_slots_is_not_worn_but_runs_its_on_equip`.

### 11. GetActionRef outside OnActivate: the reference's last activator

**What.** `crates/fnv-game/src/functions/refs.rs` (`action_ref_of`, `get_action_ref`,
`is_action_ref`): inside OnActivate or a trigger block nothing changes; outside them,
GetActionRef and IsActionRef answer with the reference that activated the calling reference
last (`Game::action_refs`), as upstream's bare `Activate` already does. A reference nobody
activated still has none.

**Why.** Workbench Repairs replaces the workbench's script (FalloutNV.esm's
CraftingWorkbenchRecipesScript, SCPT 0x0013E11C) with one that shows a message box in
OnActivate and opens the recipe menu or the repair menu in GameMode, once a button was
pressed, for whoever GetActionRef names. GameMode has no action reference here, so the
script called `Activate` on an empty reference and neither menu opened: the blank workbench
the owner reported on 2026-12-12.

**Evidence.**

- [documented] GECK wiki GetActionRef: "the reference that most recently interacted with
  the calling scripted object". `docs/spec-notes/script-functions-catalogue.md` quotes it.
- [observed] `fnvtool script decompile` of WorkbenchRepairs.esp: the button handling is in
  GameMode and reads GetActionRef there (block and function names only).
- [observed] Upstream's capture `w6d9_31` (`docs/spec-notes/cells-refs.md`): GetActionRef
  run with no activation reads 0. That still holds: only an activated reference has one.
- [observed] The ten masters call GetActionRef and IsActionRef 952 times, all in OnActivate
  and trigger blocks (`fnvtool script decompile`), where the block's own action reference
  answers first. No master script takes the new path, and no record condition (CTDA) of
  FalloutNV.esm or the five add-on masters tests either function.
- [hypothesis] The original keeps the action reference after the block: the mod works there.
  When the original forgets it (upstream saw a container's HasActionRef go back to 0 after
  its menu closed) is not known, and NVForever keeps it until the next activation.

**Checked.**

- `fnv-game` `perk_talk::get_action_ref_in_gamemode_is_the_last_activator`.
- Headless, `fnvtool script run` with FalloutNV.esm and WorkbenchRepairs.esp (activate a
  workbench, press Repair; again, press Crafting):
  - before: `call_failed Activate "called on an empty reference"`, and no menu;
  - after: the repair services menu (1058) opens for Repair, the recipe menu (1077) for
    Crafting, and nothing fails.

### 12. A restrained NPC keeps an idle that holds it in place

**What.** `engine/nvforever/src/idles.rs` (`hold_break`, used in `drive`) and
`engine/nvforever/src/residents.rs` (`think`, `breaking`): an NPC whose legs a script's idle
poses no longer breaks out of that idle while it is restrained (SetRestrained 1), either for
combat or to walk. Anyone else breaks out as before (idles.md §15).

**Why.** Ezekiel Project's takedowns restrain both actors, play a paired idle on each, and
give up the moment either idle stops: the victim is let go without the knockdown that ends
the move. The takedowns also raise an assault alarm when the player is seen, and the
victim's package may have somewhere to walk. Both broke the victim's idle in NVForever, so
the takedown ended with no knockdown (the owner's report, 2026-12-12: no knockback).

**Evidence.**

- [observed] `docs/spec-notes/actor-behaviour.md`, captures run15b_t1 and run15b_t2:
  `SetRestrained 1` on a fighter ended its combat in the original. NVForever's own AI stops a
  restrained character's walk (`residents.rs`).
- [observed] EzekielProject.esp (script and record names only): the takedown effects
  (OpComTakedown* scripts) restrain the victim and test IsIdlePlayingEx on both actors before
  their last push, PushActorAwayAlt with force 0. The kick casts a keel-over spell
  (OpComKeelOverAnimScpt) on a standing target, which knocks it out after 2 s.
- [hypothesis] That the broken idle is what stops the takedowns in play. Headless runs cannot
  show it: the takedown waits on IsPC1stPerson, which only the engine's camera changes.

**Known limits.** Not seen in play yet. If the takedowns still let go, the play log's
`idle hold: … breaks out of its idle` lines (gone for restrained NPCs now) and the
`idle_asked` events say where to look next.

**Checked.**

- `nvforever` `idles::tests::a_restrained_actor_keeps_its_held_idle_in_combat`.
- Headless (game side only), with the ten masters and EzekielProject.esp:
  - the kick's keel-over spell on Doc Mitchell knocked him out (`knocked_out`, cause fatigue;
    GetKnockedState −1);
  - upstream's PushActorAwayAlt knocks down at force 0 too (`Game::knock_down` with no
    shove).

### 13. `bool` variables in NVSEScript

**What.** `crates/fnv-script/src/compile/nvsescript.rs` (`TYPES`, `ty_word`): the
extender's second script language (`name X;`, braces) may declare `bool` variables and
parameters. Each becomes an `int` in the first grammar, which the compiler builds.

**Why.** Fallout 4 Power Armor Features writes all 29 of its scripts, and its 4 Script
Runner files, in that language. Six of the scripts declare `bool`s, and the compiler stopped
at them ("bool is not a variable type", or "expected ;" / "expected {" where a `bool`
declaration opens a line). Those six kept their bytes, so none of their extender calls ran
(see "Script units that kept their bytes" above): the Pain Train cripple, the equipped-item
list, the on-equip handling, underwater walking and two pre-activation handlers.

**Evidence.**

- [observed] FO4PowerArmor.esm's SCPT records: the editor's compile gave every `bool` the
  integer type (SLSD flags 1), as it did the `int`s (variable names and flags only).
- Upstream's type list cites the GECK wiki's NVSEScript page and has no `bool`. Whether the
  page lists it was not checked here: the wiki refused this session's earlier requests.
- [hypothesis] A `bool` behaves as an `int` at run time (0 or not 0): the editor declared it
  as one.

**Checked.** `fnv-script` `compile::nvsescript::tests::bool_is_an_integer`, and
`fnvtool ext report` over the list (below).

### 14. VATS's target outline reads a mesh the render world already holds

**What.** `engine/nvforever/src/vats_highlight.rs` (`mesh_is_skinned`, `put_copy`): the copy
of the target's shapes that VATS outlines asks whether each mesh still holds its vertices
in the main world, and reads one that does not as unskinned instead of panicking.

**Since 0.10.0.** Upstream fixed the same crash (#7847), and its fix replaced this one in
the merge (see "Moved to 0.10.0"). The test below stays and passes on it.

**Why.** Marking a target in VATS and firing crashed the game (the owner's report,
2026-12-13). The crash file named `mesh_is_skinned` in `put_copy`: a mesh whose data had
moved to the render world was read for its joint attributes, and Bevy panics on that read.

**Evidence.**

- [observed] The play log's crash file (2026-12-13, GSGeneralStore): Bevy's message that the
  mesh "has been extracted to RenderWorld", raised in `mesh_is_skinned` under `put_copy`.
- [documented] Bevy 0.20's `Mesh::try_attribute_option` returns an error for a mesh that
  has been extracted, where `attribute` panics (bevy_mesh 0.20.1, `MeshAccessError`).

**Checked.** `nvforever` `vats_highlight::tests::a_mesh_given_to_the_render_world_is_read_without_a_panic`
(a mesh moved out with `take_gpu_data` reads as not skinned), and the other VATS outline
tests.

### 15. The player's contacts: what its capsule touches

**What.** `engine/nvf-play/src/jip_physics.rs` (`view_of`, `CONTACT_REACH`): a character's
contacts (JIP's GetContactRefs, and everything else that reads `PhysView::contacts`) are the
references a capsule 5 units larger than the character's overlaps: the floor it stands on,
the wall it presses against, a person beside it. A placed reference's contacts are read as
before.

**Why.** The Climbing mod (ESP-less) lifts the player 2.5 units a step while forward and
jump are held against a wall, but only after it asks for the player's contacts and gets a
list. A character is not a placed reference, so the list came from nothing and was always
the null array: the mod stopped every step before its SetPos (the owner's report,
2026-12-13: no lift and no animation when holding space).

**Evidence.**

- [observed] Headless, with the mod's files: the hold timer reached its threshold and the run
  ended at the contact check every time, before SetPos and the idle.
- [observed] Upstream's JIP list getters give the null array for no items (jip10 probes), so
  the empty list is read as "none" by the mod as written.
- [hypothesis] The game's character controller reports what it touches, the floor and a wall
  included: the mod could not climb in the original otherwise. 5 units is past the 3.5-unit
  rest gap a character keeps over terrain (physics.md §6.2) [design].
- Terrain has no reference and is never listed.

**Checked.** `nvf-play` `jip_physics::contact_tests::the_player_touches_its_floor_and_wall`
(floor and wall listed, a wall 300 units away not). Change 9 already makes the lift itself.

**Tried and taken out.** A flag on `fnv-phys`'s character marking a script's lift, on the
idea that the physics undid it: a test showed the lift held without it, so it went.

### 16. Script Runner files written in NVSEScript

**What.** `crates/fnv-script/src/compile/mod.rs` (`compile_mod_runtime`) and
`crates/fnv-game/src/game.rs` (`run_statements`): a mod's text compiled at run time (a
Script Runner file, CompileScript's) that is written in NVSEScript (`name X;` then braces) is
translated to the first grammar first, as the console's line already was. A unit with no
statements outside its blocks and a Function block (a Script Runner file written as
`fn () { … }`) runs that block.

**Why.** Fallout 4 Power Armor Features' four Script Runner files are written so. The first
grammar read them as they were and stopped at the first `//` or `fn ()`: none ran, so the
mod never wrote its MCM page list, and MCM Extender showed its menu blank (the owner's
report, 2026-12-13).

**Evidence.**

- [observed] The play log: the four files "skipped" at game restart and load, "syntax:
  unexpected /" and "unexpected )"; "MCM Extender: Loaded 2 mod menus".
- [observed] Headless: calling the mod's MCM function wrote its menu file with 2 pages, the
  first of 31 options. The files themselves are not quoted here.
- [hypothesis] The original runs a Script Runner file's `fn ()` body when it runs the file:
  the mod ships them so and its menu works in the game.

**Checked.**

- `fnv-script` tests `nvsescript_runner` (a runner-shaped NVSEScript file compiles to a
  Function block with nothing outside it; a first-grammar file is unchanged).
- `fnvtool ext script-runner --udf --run` over the list, before and after: 82 Script Runner
  files, 78 compiled before and 82 after (the four are FO4PA's); none stops when run; 72
  user-defined function files compile both times.
- `fnv-game` integration 1,903 passed and library 845 passed (`run_statements` runs every
  result script and console line).

### 17. itr-NVSE reported installed

**What.** `crates/fnv-script/src/vm/jip.rs` (`PLUGINS`): `IsPluginInstalled "itr-nvse"` gives 1
and `GetPluginVersion "itr-nvse"` gives 10100. The engine already runs itr-NVSE's `ITR:`
events and functions.

**Why.** With change 16, Fallout 4 Power Armor Features' start-up check ran for the first
time. It asks for itr-NVSE at 1.1.0 or above and showed its "install itr-NVSE" message,
because the plugin was not in the list of plugins NVForever reports (the owner's report and
screenshot, 2026-12-13).

**Evidence.**

- [observed] FO4PowerArmor.esm's start-up script compares `GetPluginVersion "itr-nvse"` with
  10100 for "1.1.0". Its six other plugin checks already pass. No other plugin in the list
  asks about itr-NVSE (a scan of every plugin and script file in the 545 folders).
- [design] `UNOBSERVED_VERSION` (9999) is below 10100, so the lowest number the list asks
  for is reported instead.

**Checked.** `fnv-game` `synthetic::built_in_plugins_report_installed` (itr-NVSE installed and
not below 10100).

### 18. A scripted shot passes a body it starts inside

**What.** `crates/fnv-combat/src/projectile.rs` (`Projectile::pass_through`) and
`engine/nvf-play/src/combat.rs` (`PhysView::bodies_at`, the scripted-shot loop): a
FireWeapon shot passes the bodies that hold its starting point (an NPC's hit volume, the
player's capsule), as it passes its shooter. Other shots are unchanged.

**Why.** B42 Melee Bash moves a marker to the player's head and fires a fan of short
"attack rays" from it. Each ray struck the player at its start: 0 damage, the player's hit
line and the red screen flash, and no ray reached the target, so there was no stagger and
no damage (the owner's report, 2026-12-13).

**Evidence.**

- [observed] The owner's play log (2026-12-13 05:14): `B42BashAttackerREF` moved to 121
  units above the player's feet, then FireWeapon of `B42BashAttackRayWeapon` four times,
  each "hits the player for 0.0" on the head.
- [hypothesis] In the original a ray does not strike a shape it starts inside (ray casts
  report the shapes they enter): the mod's bash works there.

**Checked.** `nvf-play` `combat::tests::a_shot_from_inside_a_body_passes_it` (a point in the
player's capsule names the player, one in an NPC's volume names the NPC, one in the air
none; a ray from the player's head that passes the player strikes the NPC in front). Not
yet played.

### 19. The player uses furniture a script created

**What.** `engine/nvforever/src/furniture.rs` (`created_pose`, `Furnishings::plan`): when the
load order does not place the furniture the player uses, its base, position, turn and
scale come from the reference's state in play.

**Since 0.10.0.** Upstream's `furniture::placed_at` does this for any reference the game
made at run time, and replaced `created_pose` in the merge (see "Moved to 0.10.0").

**Why.** NV Animated Portable Bed's bed, set down from the inventory with PlaceAtMe, shows
its "Sleep / Pick up" menu. Its Sleep button activates the bed, and the player's use
stopped at "no such reference": nothing happened (the owner's report, 2026-12-13). "Pick up"
already worked.

**Evidence.**

- [observed] The owner's play log (2026-12-13 05:15): the menu answered with button 0, "the
  player uses furniture FF000033 (a script's Activate)", then "the player cannot use
  FF000033: no such reference".
- [design] A created reference's state holds its base, place and turn; its scale is
  SetScale's (`fnv_game::functions::scale_of`).

**Checked.** `nvforever` `furniture::tests::a_created_bed_has_a_pose_for_the_plan` (a bed
placed at run time from an authored FURN record gives its base, place, turn and scale; an
unknown reference, or no game, gives nothing), the other furniture tests, and clippy.

**Played** on 2026-12-14 (23:08): Sleep on a bed set down still stopped at "no such
reference". The look-up read the script runtime's stand-in world, which has no references
that scripts made. The test had made its bed in the runtime's own world, so it never met
the stand-in. Fixed in change 30.

### 20. A reference put at the player's eye or in the player's body passes the player

**What.** `crates/fnv-game/src/nvse_jip13.rs` (`Game::note_player_stand_in`,
`Game::stands_in_for_player`, MoveToReticle), `crates/fnv-game/src/nvse_jip2.rs`
(MoveToCell), FireWeapon (`functions/fighting.rs`) and FireWeaponEx (`nvse_jip14.rs`),
`crates/fnv-game/src/combat.rs` (`CombatRequest::Fire`'s `passes_player`), and
`engine/nvf-play/src/combat.rs` (`Combat::player_stand_ins`, the scripted-shot loop).

A script can put a reference that is not an actor in one of two places:

- at the player's eye: MoveToReticle, within 16 units of the reticle's start;
- inside the player's body: MoveToReticle or MoveToCell, in the player's interior cell or
  worldspace, within 22 units of the player's feet across and up to 128.9 above them (the
  engine's player capsule).

That reference then stands in for the player for as long as it stays where it was put
(within 1 unit), even after the player moves on. Its FireWeapon and FireWeaponEx shots
pass the player's body. Once it is moved elsewhere, they no longer do. Other shots are
unchanged.

**Why.** After change 18 the bash "just damages the player" (the owner's report,
2026-12-13). B42 Melee Bash puts its ray caster at the start of a bash:

- first person: at the eye;
- third person: on the player's own x and y, 90 units above the feet (50 when sneaking).

It then fires one ray a frame from there for five frames. The rays struck the player's
head for 0 damage, and the player died right after (see CODE-MODS.md, Critical Damage
Overhaul). Change 18 passes only a body that holds the ray's start, and these rays started
outside the player's body.

**Evidence.**

- [observed] The owner's play log (2026-12-13 14:08–14:09) shows four bashes by
  `B42BashAttackerREF` (`FD000F26`), which the engine did not draw. Each bash fired its
  `B42BashAttackRayWeapon` rays from one point, one ray a frame. In the fourth bash, two
  rays "hit the player for 0.0". After them the log reads "the player died (no hit: an
  effect's drain or a script)", in first person.
- [observed] B42's script, decompiled with `fnvtool script decompile` (not quoted here),
  places its caster as described above.
- [hypothesis] In the original the bash does not strike the player. Two ways this could
  happen: a ray does not meet a body it starts inside, or the player's body does not stop
  the shots of a marker put in it. Either way, such a marker stands in for the player here.

**Checked.**

- `fnv-game` `jip13::a_caster_standing_in_for_the_player_fires_past_it_along_its_node`:
  - MoveToReticle 0 at the eye, even an eye outside the body: the caster stands in, and
    still does after the player walks on;
  - MoveToCell into the body: it stands in;
  - moved back to its holding cell, moved with SetPos, or put out at what the reticle
    meets: it does not;
  - an NPC put in the body does not stand in;
  - FireWeapon's request carries the result.
- `nvf-play` `combat::tests::a_stand_in_shot_passes_the_player_who_walked_on`: a ray from
  behind a player who walked on strikes the player unless passed; passed, it strikes the
  NPC ahead.
- `combat::tests::a_shot_from_inside_a_body_passes_it` now also checks B42's third-person
  points.
- Not yet played.

### 21. FireWeapon from a reference not drawn leaves its model's ProjectileNode

**What.** `crates/fnv-game/src/nif_blocks.rs` (`SceneMirror::untold_sets`,
`untold_shot_node`, `ask_model_nodes`, SetNifBlockTranslation and SetNifBlockRotation),
`crates/fnv-game/src/nvse_amata.rs` (Update3D), FireWeapon (`functions/fighting.rs`), and
`engine/nvf-play/src/combat.rs` (`script_shot`).

When the engine draws no model for a reference that is not an actor, the scripts'
SetNifBlockTranslation and SetNifBlockRotation on its nodes are kept. FireWeapon then
starts the shot at the model file's ProjectileNode, with those sets in place of the file's
values. The node is placed through the nodes above it, leaving out the root's own
transform, then by the reference's place, turn and scale. When a script turned a node on
the way, the shot goes along the node's +Y; otherwise it goes along the reference's
heading, as before.

The kept sets are dropped on Update3D and when the engine draws the reference. A reference
put to stand in for the player (change 20) has its model file read at once, ahead of its
first shot. Drawn references are unchanged: they use their node's place only.

**Why.** B42's caster is a hidden marker that the engine did not draw. So every bash ray
left its centre level, along its heading. The script's per-ray settings did nothing:

- the node's offset: a fan from 20 units right to 20 units left;
- the node's turn: pitched at the target's head (first person) or with the look (third
  person), and ±4° across the fan.

Rays at a target below or above eye level missed: no stagger, no damage.

**Evidence.**

- [observed] The play log: "nif mirror: 1 more watched reference(s) not drawn, first
  FD000F26", and each bash's rays all "from" one point.
- [observed] `B42\Bash\AttackRayCaster.nif`, read with `fnvtool nif decode`: a root
  `Weapon` at (0, 35, 0), its child `ProjectileNode` at rest, and a hidden shape.
- [observed] world.md §4: the reference's transform replaces the model root's own, and it
  turns by `Rx(−x)·Ry(−y)·Rz(−z)`. A node's angles follow `SceneNode::rotation`.
- [hypothesis] A shot leaves along its node's +Y. B42 turns the reference to the heading,
  pitches the node about X and turns it about Z.
- [design] A file's own turn of the node is not taken as the aim:
  `traps\pitchingmachine01.nif` turns its ProjectileNode about 90° in the file.

**Checked.**

- `fnv-game` `jip13::a_caster_standing_in_for_the_player_fires_past_it_along_its_node`:
  - the caster turned east, with its node 20 to the right and pitched 30° down: the shot
    leaves 20 units south of the caster, aimed east and 30° down, and the root's 35 is
    left out;
  - after Update3D: the caster's own place and heading.
- `nvf-play` `combat::tests::a_script_shot_takes_its_nodes_aim`: the node's aim, made a unit
  vector; none, zero or not a number gives the heading.
- Not yet played.

### 22. A script's shot from a reference that is not an actor hits with no attacker

**What.** `engine/nvf-play/src/combat.rs`: `By::not_actor`, and the hit of a shot on an
actor. FireWeapon or FireWeaponEx from a reference that is not an actor (an activator, a
static, a marker) now hits an actor with no attacker, unless a script made an actor the
shot's source. Scripts see the difference:

- an OnHit event handler gets 0 as the attacker;
- OnHit blocks run with no attacker;
- GetHitAttacker gives 0, and the target's last hit names nobody.

The ray itself credits no kill and no XP; a script's KillActor still names its own killer.
The struck actor no longer turns on the reference. Unchanged: the shot's source (still the
reference), hits on objects, harmless shots, and every shot an actor fires.

**Why.** After changes 20 and 21 the bash damages the NPC, but the NPC neither staggers nor
turns hostile (the owner's report, 2026-12-13). B42's stagger does not come from the ray. It
comes from B42's own OnHit event handler, which the mod sets only while a bash runs:

- a hit whose attacker is a valid form, it takes for a door or a container struck (its lock
  bashing). It plays a sound and does nothing to an actor;
- a hit with no valid attacker, on an actor, gets the actor branch: its own damage, a
  hit-reaction idle (the stagger), a push back, a knockdown on a roll, and its perks.

Here the hidden caster was the attacker, so every bash took the door branch. The NPC also
fought the caster, not the player.

**Evidence.**

- [observed] The owner's play log (2026-12-14 00:37 UTC): five rays struck Easy Pete for 2,
  1, 2, 1 and 1. The log reads "EasyPeteRef 0x00104C80 (neutral) is attacked by
  B42BashAttackerREF 0xFD000F26 and fights back". It also shows one sound of the handler's
  door branch at the player (`0x000A5D43`), and no hit reaction on him.
- [observed] B42's handler, decompiled with `fnvtool script decompile` (not quoted here),
  first asks its list of 25 ray projectiles (`B42BashHitProjList`). It asks about the hit's
  projectile, or else the attacker. Then it branches on whether the attacker is a valid form,
  as above. The actor branch plays `B42HitReactionA`, whose `HitReaction\HitA.kf` ships with
  the mod.
- [documented] For a ranged hit on a reference that is not an actor, OnHit's subject is the
  projectile (the GECK wiki, as cited at `Game::hit_object`). That is why B42 asks about the
  attacker as well.
- [observed] A vanilla call on an empty reference gives 0 and the script goes on (the o5_00
  capture, `Host::call` in `fnv-game` `game.rs`). IsInList is among those calls, so the
  handler's question about an empty attacker does not stop it.
- [hypothesis] The original gives OnHit an actor as the attacker, and none for a shot from
  a reference that is not one. Only then do B42's own rays reach its actor branch, and the
  mod staggers in the original.

**Checked.** `nvf-play`
`combat::script_shot_attacker_tests::a_static_s_shot_hits_with_no_attacker`:

- a placed static's FireWeapon strikes an NPC with no attacker: in the hit message, in the
  last hit and for GetHitAttacker;
- an OnHit handler shaped like B42's takes its actor branch;
- an NPC's own shot, the control, keeps the NPC as attacker and takes the other branch.

Not yet played.

### 23. A hit by a reference standing in for the player is held against the player

**What.** `engine/nvf-play/src/combat.rs`: `By::for_player` and `apply_hit_blamed`. Take
the reference of change 22 when it stood in for the player as it fired (change 20). The
message of its hit on an actor (`ActorHit`) names the player as who hit, and what reads it
reacts as to the player's own hit:

- provocation (`Game::attacked_by`, fed by nvforever `detection`):
  - a neutral actor turns on the player, and the assault is a crime;
  - a friend turns at once out of combat; in combat, and for an ally, the usual number
    of friendly hits pass first (hits under 0.5 s apart count once, so one bash's five
    rays are one hit);
  - one that ignores friendly hits ignores it;
- the alarm (`Game::hurt_by`);
- the target's health bar and the battle's sides.

Scripts still see no attacker (change 22).

**Why.** The owner asked that a bash make a friendly NPC hostile (2026-12-13). With change 22
alone, the struck actor would blame nobody. B42's caster acts for the player.

**Evidence.**

- [design] The owner's request.
- [observed] B42's handler names the player in its own calls: as the killer (KillActor),
  the one the target is pushed away from (PushActorNoRagdoll) and the one who cripples a
  limb (CrippleLimb). It sends an assault alarm itself only for its knockout perk.
- [hypothesis] Whether the original's bash turns a friendly NPC hostile was not observed.

**Checked.** `nvf-play`
`combat::script_shot_attacker_tests::a_stand_in_s_hit_is_held_against_the_player`:

- the static, put in the player's body with MoveToCell as B42's third person does, strikes
  the NPC, and its hit message names the player;
- GetHitAttacker still gives none, and the handler still takes its actor branch.

The provocation rules are upstream's, with their own tests. Not yet played.

### 24. GetOptionalPatch answers what NVForever does

**What.** `GetOptionalPatch` answered 0 for every name. It now answers whether NVForever does
what JIP LN's patch of that name does:

- `uNPCPerks`: 1. NVForever's actors already hold the perks scripts give them: AddPerk,
  HasPerk and RemovePerk work on any actor (`fnv-game` `functions::player`). That is what
  the patch's first mode unlocks.
- The five patches NVForever has as named options of its own answer that option's setting:
  `bNPCWeaponMods` (`npc-weapon-mods`), `bLocalizedDTDR` (`localized-dt-dr`),
  `bSneakBoundingBoxFix` (`sneak-bounding-box`), `bLoadScreenFix` (`location-load-screens`)
  and `bQttSelectShortKeys` (`quantity-select-short-keys`).
- Any other name: 0, as before.

`SetOptionalPatch` changes nothing; it writes a log line naming the patch.

Where:

- `crates/fnv-game/src/optional_patches.rs` (new): `PatchOptions`, `Game::optional_patch`;
  the field `Game::patch_options`; the two functions in `nvse_gaps.rs`.
- `engine/nvf-play/src/optional_patches.rs` (new): `PatchOptionSettings` and `sync`. Four of
  the options are kept outside the tweak settings. They reach the scripts' game before any
  script runs (`script.rs` `run_scripts`), they stay when a save is loaded
  (`Runtime::restore_save`), and they follow a change made in the pause menu (`sync`, each
  frame).

NVForever still reads nothing from `jip_nvse.ini`. Upstream's ruling
(`docs/design/extender-compat.md` §8.4) makes each wanted patch a named NVForever option.

**Why.** Fallout 4 Power Armor Features stopped at every start and every load with a message
box asking for JIP LN NVSE's uNPCPerks option, though the owner's `jip_nvse.ini` sets
`uNPCPerks=2` (reported 2026-12-13). Its game-restart and load-game functions ask
GetOptionalPatch about uNPCPerks before anything else, and stop when the answer is under 1.
The rest of their set-up never ran.

**Evidence.**

- [observed] FO4PowerArmor.esm's script source: both functions make that check first. The
  load-game one also asks SetOptionalPatch to turn the patch on before it stops.
- [observed] Play log `nvforever-20261214-024117-2816.log`: the restart function printed
  the requirement to the console and the load-game function showed the message box. Headless
  with the build before this change (`fnvtool ext script-runner --run --detail` over
  FalloutNV.esm and FO4PowerArmor.esm): the four Script Runner files ran, and the only
  diagnostic was that printed requirement.
- [observed] Other plugins of the list ask too, in their script source:
  - Titans of The New West asks `bLocalizedDTDR` and keeps the answer in an aux variable;
  - Unofficial Patch NVSE Plus asks `bEnableFO3Repair`;
  - Vanilla UI Plus asks `bEnableBigGunsSkill`;
  - More Perks v3 asks SetOptionalPatch to turn `uNPCPerks` on at every load.

  With the owner's settings (`localized-dt-dr` off), each of those gets 0 as before.
- [documented] The answer is 0 or 1 (GECK wiki GetOptionalPatch). The patch names, and what
  `uNPCPerks` does, come from the comments in JIP LN NVSE's `jip_nvse.ini` (the owner's
  copy).
- [observed] A name the original does not know answers 0 (probes gaps2 and gaps4).
- [design] Answering for NVForever's own behaviour, not for JIP's INI, follows upstream's
  ruling §8.4.
- Not built: uNPCPerks's second mode, which gives human NPCs a random trait and a perk for
  every three levels. The owner's INI asks for it. It would be a named option of its own.

**Checked.**

- `fnv-game` `optional_patches::tests`, 4 passed:
  - uNPCPerks answers 1, whatever its case, and a check of FO4PA's shape passes;
  - names with no option answer 0;
  - each of the five options answers its own setting and no other;
  - SetOptionalPatch changes nothing.

  With the old answer (0 for every name), three of the four fail.
- `nvf-play` `optional_patches::tests`, 3 passed:
  - the game takes the settings and follows a change;
  - a setting that is not there is off;
  - a save's load keeps them.

  Without the carry across a load, the last fails.
- Headless over FalloutNV.esm and FO4PowerArmor.esm, the build before this change and this
  one side by side [observed]:
  - `fnvtool ext script-runner --run --detail`: the four Script Runner files run with both.
    The printed requirement, the only diagnostic before, is gone, and nothing else is
    reported.
  - `fnvtool script run`, a new game that then calls FO4PA's two set-up functions, as its
    Script Runner files do. Before, the load-game function left its quest's string empty,
    and the restart function wrote no version number: both stopped at the check. Now the
    string is set and the version number written: both run past it. GetOptionalPatch for
    uNPCPerks gives 0 before and 1 now.

Not yet played.

### 25. Rideable creatures: movement groups walk, and riders stay on their mount

**What.** Five parts, for mods that ride creatures:

1. **A movement group walks its actor.** `PlayGroup` with `Forward`, `Backward`, `Left`,
   `Right` or their `Fast` runs, on an actor whose locomotion set has that clip with root
   motion, no longer plays the clip in place in the idle slot. The actor walks that way from
   its heading:
   - at its stance's walking or running speed (the speeds its AI walks at), times that
     clip's pace against the gait's forward clip;
   - restrained or not, and with its AI on or off; its package waits meanwhile;
   - by the character controller, so it collides and follows the ground;
   - drawn by its own locomotion: a backward or sideways walk plays the clip its step
     calls for.

   The walk lasts until `Idle`, another group or `SkipAnim` is asked, `Reset3DState` runs,
   or the actor is no longer drawn. Then its character stops once and its AI goes on.
   `IsAnimPlaying` answers the group meanwhile.
2. **Of an actor's group requests taken in a frame, only the last counts.** Before, a script
   asking `Idle` and then `Forward` in one pass made `Forward` wait behind the fading `Idle`,
   every frame.
3. **A SetAngle of an actor such a group walks turns the walk.** Before, every SetAngle of an
   actor counted as a move by script, which sets the actor's AI afresh and drops its
   character; a rider's turn keys call it every frame. SetPos, and SetAngle of any other
   actor, are as before.
4. **The player travels only to the last place a frame's scripts put them.** `SetPos` moves one
   axis a call, and each call made its own travel, through places that mix the old and the
   new axes.
5. **A rider a script keeps on a mount stays on it** (`nvf-play` `ride.rs`, new). A script's
   move of the player, in the same place and within 256 units of them, onto a living actor's
   block is made exactly and at once, with no travel and no loading screen. The block test:
   from 8 units over the block's bottom to 32 over its top, within 16 units of its radius.
   Until the first physics step after a frame with no such move:
   - the player's character is carried by the mount's character, at the offset the script
     gave from the mount's place (held where put when the mount has no character);
   - it does not fall, play the jump loop, get pushed out of the mount's block, or move by
     the controls.

   A move within a second of the last one onto a mount, within the same reach, puts the
   player on the ground under it at once (a mod's dismount).

Where:

- `crates/fnv-game/src/anims.rs`: `ScriptMove`, `ObjectAnims::set_script_move` and
  `script_move`; `reset` and `SkipAnim` clear it.
- `crates/fnv-game/src/functions/refs.rs` `placed_by_script`: part 3.
- `crates/fnv-ai/src/carry.rs`: `Mover::walk_by`, `Agent::scripted`, `Ai::scripted_walk` (at
  the top of `step_actor_inner`, after the dead and rooted checks), `scripted_speed`.
- `engine/nvforever/src/actor_groups.rs`: parts 1 and 2 (`script_move_of`, `last_per_actor`).
- `engine/nvforever/src/residents.rs`: `PhysMover::walk_by`. A walking actor keeps its
  character when restrained or not travelling, and is drawn moving, as a strafe when its way
  is not ahead.
- `engine/nvf-play/src/script_events.rs`: part 4.
- `engine/nvf-play/src/ride.rs` (new), `script.rs` `run_scripts` (the travel branch) and
  `player.rs` `step` (the hold, after the furniture's): part 5.

**Why.** The owner asked for the list's two riding mods to work: Um Mounts III
(`UmMountsIII.esp`) and Illyism's rideable creatures ported to New Vegas
(`IllyismRideableCreaturesNV.esp`). Headless, both mods' scripts run through. The engine
did not do what their scripts ask [observed: NVForever's own source, read for this]:

- the mount never moved: a movement group played in place;
- Um Mounts III asks `Idle` and then `Forward` of its mount every frame W is held, so even
  the clip never played;
- turning the mount set its AI afresh every frame;
- the rider fell between the scripts' moves, was pushed out of the mount's block, and a move
  down dropped them through the mount to the ground;
- getting on and Um Mounts III's dismount went past the 32 units of change 9, so each was a
  travel behind a loading screen.

**Evidence.**

- [observed headless] `fnvtool script run` over FalloutNV.esm and the two plugins:
  - Illyism: activating the mount and choosing to ride restrains it, puts the player 30
    units over it, and asks `FastForward` while W is held. A and D turn the mount and the
    player together; Space ends the ride. Its first riding frame put the player at six
    places in turn, x 0 then y 0 and z 0, before the mount's.
  - Um Mounts III: buying a mount places it at the stable's marker. Activating it disables
    the controls and puts the player on its spine with `SynchronizePosition`. While W is
    held, it asks `Idle` and then `Forward` of the mount every frame. D turns mount and
    player. Space puts the player 105 units beside the mount and gives back the controls.
  - Neither mod calls a function the engine lacks or has as a stub (`fnvtool script stubs`).
- [hypothesis] The original moves an actor playing a movement group by the clip's root
  motion, restrained or not. Both mods move their mounts with nothing else, and the original's
  creatures move at their clips' root-motion pace (docs/spec-notes/actors.md §8.10). The
  pace of a group other than `Forward` and `FastForward` is the share its clip has [design].
- [hypothesis] Each `PlayGroup` replaces the one before at once; the last of a frame is what
  shows.
- [hypothesis] SetPos is applied at once (as for change 9), and an actor's collision holds up
  whoever stands on it; the mods are made for that. The rider's hold stands in for that
  collision [design].
- [design] The reach (256), the block margins, the one-second dismount window and the
  bounds on a group's share.

**Checked.**

- `fnv-game`:
  - `anims::tests::script_move_groups` and `script_moves_kept_and_reset` (new). The six
    movement groups give their ways in any case; `Idle`, the turns and other groups are not
    moves; a move is kept per actor until cleared or reset.
  - `functions::script_function_audit_fixes` now also turns, with SetAngle, an actor a group
    walks: its AI is not set afresh. A SetPos still sets it afresh.
  - All 35 test binaries pass, 3,125 tests (4 ignored): the library 851 (2 ignored),
    integration tests 1,904 (1 ignored).
- `fnv-ai` `a_movement_group_a_script_plays_walks_the_actor` (new): a restrained actor facing
  east walks east at its walk (200 units in 2 s), back west at half its run, then left of
  north with its AI off. The game is told each place. When the group ends, its character is
  stopped once and nothing walks it after. All of fnv-ai's 381 tests pass.
- `nvforever` `actor_groups::tests` (3 new):
  - an actor's last request of a frame counts, in the order the last requests came;
  - movement groups walk at their clip's share of the gait's forward pace, within bounds;
  - turns, `Idle`, other groups, clips the set has not and clips without root motion do
    not walk.

  With `residents::`, 51 passed.
- `nvf-play`:
  - `ride::tests` (6 new). Feet over a block (Illyism's 30 units up, Um's spine) are on it.
    Feet on the ground beside it, under it, past its margin or high over it are not, nor
    feet over the player's own block. The nearest of two mounts is taken. A hold lasts while
    scripts renew it and lets go the step after. The dismount window, reach and carry are
    checked too.
  - `script_events::tests::the_player_travels_only_to_the_batchs_last_place` (new).

  With the other `script_events::` tests, 27 passed.
- Mutation checks. Each fix was taken out in turn, and its test then failed:
  - SetAngle always sets the actor afresh: the fnv-game test;
  - no scripted walk in the AI: the fnv-ai test;
  - every request of a frame kept: `an_actors_last_request_of_a_frame_counts`;
  - every player move a travel: `the_player_travels_only_to_the_batchs_last_place`;
  - feet at a block's foot counted as on it: `feet_beside_or_under_or_far_over_it_are_not`.
- Clippy at the root and in `engine/`: clean, but for upstream's vendored `gilrs`.

Headless runs neither draw nor walk actors, so the walk and the hold are checked only by the
tests above.

Not yet played.

### 26. An actor's node in the world, a rider kept at it, and a vendor's stash from another plugin

**What.** Four parts:

1. **The world place of an NPC's or a creature's node counts its place once.** The mirror
   (`engine/nvforever/src/nif_mirror.rs`, `mirror_game_impl`) now tells an actor's rig root
   in the reference's own frame, as it already did the player's. The root's place in the
   game's space comes from its entity and those above it, up to the world root (`World` or
   `Staged world`, `game_space`). The script side then adds the reference's place
   (`fnv_game::nif_blocks::node_place`). Before, the root was told at its entity's own
   transform, which already holds the reference's place, so the place was counted twice.
   That was wrong in every world answer about an actor's nodes:
   - GetNifBlockTranslation, GetNifBlockTranslationAlt and GetNifBlockRotationAlt in
     world space;
   - SynchronizePosition and MoveToNode to an actor's node;
   - FireWeaponEx from an actor's node, PlaySound3DNode at one;
   - JohnnyGuitar's node distances.
2. **A rider kept at a living actor's node rides it.** When the last tick's
   SynchronizePosition kept the player at the node of a living NPC or creature, the game
   tells which actor and where (`fnv_game::Game::player_synced_to`, set in `jip13_tick`).
   The player's move to that place (within `ride::KEPT_AT`, 0.5 units) is onto that actor,
   with no block test and no reach: change 25's hold and carry follow.
   (`engine/nvf-play/src/script.rs` `run_scripts`, the travel branch; `ride.rs` `kept_at`.)
3. **A place SynchronizePosition keeps the player at brings no teammate.**
   `fnv_game::functions::refs::put_ref_kept` moves the reference as `put_ref` does, without
   `Game::bring_teammates`. Before, each exterior cell a rider crossed brought the player's
   companions beside them.
4. **A vendor sells from a container another plugin put in its cell and gave it.**
   `engine/nvf-play/src/menu/model.rs` `owned_stock_with` and `another_plugin`;
   `menu.rs`, the barter branch. The container must be:
   - owned by the merchant (its base or its reference);
   - now in the merchant's cell;
   - from a plugin other than the merchant's own (`GameData::form_owner` of each).

   Upstream's two kinds are kept: a container of an Allow Sell faction, and one a script
   moved there. A container the merchant's own plugin placed in its cell is still left out
   (#6193).

**Why.** The owner played change 25 on 2026-12-14. They bought Um Mounts III's giant
cazador and got on it. They were "spawned somewhere random up high and then dropped". Chet
did not sell the mount deeds (the misc items).

**Evidence.**

- [observed: play log 2026-12-14, the Windows build under Proton]
  - The cazador was placed at (-69925, 3448, 8358) and stood at (-69943, 3469, 8356).
  - On getting on, SynchronizePosition moved the player to (-1436, -11008, 16828). That is
    the cazador's place turned by its heading and added to itself, 116 units up. The move
    was out of the loaded area, so it went behind a loading screen. The player fell from
    there.
  - The log has no `ride:` line: change 25's hold never took the player.
- [observed: `fnvtool` on UmMountsIII.esp]
  - The cazador's script keeps the rider at its tail bone with SynchronizePosition.
  - Its dismount first syncs the player to a node the cazador does not have. In the engine
    that moves nothing, so the dismount's SetPos is a plain move.
  - Its deeds are in a sack (`UmMountSaleContainerChet`). The sack is owned by Chet's NPC
    (`GSChet`) and placed, locked, in his store (GSGeneralStore). Nothing else in the
    plugin links it to Chet: no faction, merchant container or script.
- [observed: the giant cazador's skeleton] At the mount's scale 2, its tail bone is about
  60 units behind and 105 up from its root. [hypothesis] A rider kept there need not be
  over the mount's block, which change 25's test asks for.
- [observed: a scan of the profile's 398 active plugins, 2026-12-14] Containers owned by a
  vendor in the vendor's cell:
  - from a plugin other than the vendor's: 72 containers at 31 vanilla vendors, from eight
    mods (Another Kick in the Head, Ammo Crafting Schematics, Cowboy Coffee, Classic
    Fallout Weapons Remastered, Dragonskin Tactical Outfit, Cyberware, AQS Sackful of Hats,
    Um Mounts III);
  - from the vendor's own plugin: 37, among them the vanilla toolboxes and cash registers,
    Blake's stand boxes, Claim the Mojave's shop crates.
- [hypothesis] The original sells from a container its vendor owns in the vendor's cell.
  The eight mods stock their vendors this way, and those goods are sold nowhere else.
- [hypothesis] Kept places are not a MoveTo, so they bring no teammates. A rider crosses the
  exterior cells while a companion follows on foot.
- [design] The 0.5-unit match, and leaving the vendor's own plugin's containers out (as
  #6193 decided).

**Checked.**

- `fnv-game`:
  - `jip13::a_player_kept_at_a_living_actors_node_rides_it` (new):
    - kept 10 over an NPC's node: the player is there and told as its rider, at that place;
    - at a node it lacks: not moved, no rider;
    - dead: no rider;
    - a static's node: moved there, no rider;
    - let go: nothing.
  - `synthetic::a_place_the_player_is_kept_at_brings_no_teammate` (new): kept at a node in
    another cell, the teammate stays; a MoveTo there brings it.
  - All 35 test binaries pass, 3,127 tests (4 ignored): the library 851 (2 ignored),
    integration tests 1,905 (1 ignored), `synthetic` 193 (1 ignored).
- `nvforever` `nif_mirror::player_models_tests::an_actors_node_in_the_world_counts_its_place_once`
  (new). A creature's rig sits under a world root and a cell's entity, turned on three axes
  and scaled 2. GetNifBlockTranslation's world answer for its root is its place, and for its
  bone the place plus the bone as drawn. With the other `nif_mirror::` tests (the
  attachments' and the camera overlay's among them), `actor_groups::` and `residents::`,
  145 passed.
- `nvf-play`:
  - `ride::tests::the_syncs_own_move_only` (new): the sync's own place matches; the
    dismount's 105 aside and 25 up, 1 unit up, or NaN do not.
  - `menu::model::tests::barter_sells_from_another_plugins_stash_of_its_own` (new):
    - only the merchant's own stash from another plugin is added;
    - its goods show in the merchant's column;
    - the same plugin, or a container or merchant made in play, are not "another plugin".
  - With the other `ride::` and `menu::model::` tests, 91 passed.
- Mutation checks. Each fix was taken out in turn, and its test then failed:
  - the actor's root told at its entity's transform again:
    `an_actors_node_in_the_world_counts_its_place_once`;
  - a kept place bringing the teammates: `a_place_the_player_is_kept_at_brings_no_teammate`;
  - no actor check, no death check, nothing cleared each tick, or the place told without
    the sync's offset: `a_player_kept_at_a_living_actors_node_rides_it`;
  - the match widened to 200 units: `the_syncs_own_move_only`;
  - another plugin's stash not counted: `barter_sells_from_another_plugins_stash_of_its_own`.
- Clippy at the root and in `engine/`: clean, but for upstream's vendored `gilrs`.

The travel branch (part 2) and the barter menu's plugin lookup (part 4) run only in the
game, so they are checked through the functions above, not on their own.

Played on 2026-12-14 [observed: play log, 18:39 local time]:
- Chet's barter sold from six containers, Um Mounts III's sack (`0xC3001937`) among them.
  The owner bought the giant cazador, and the mod placed it.
- Getting on kept the player at the cazador's tail, not in the sky.
- Riding it hit a loading screen at each step (change 27).

### 27. A rider on a bought mount: told after the scripts' frame, and carried from its character

**What.** Two parts, for mounts that scripts make. Each Um Mounts III mount is one: buying
it places it with PlaceAtMe.

1. **The game says which actor SynchronizePosition keeps the player on, without reading its
   world.** Change 26 asked after the scripts' frame, in `nvf-play`'s travel branch. By
   then the played world is back with the engine (`script.rs` `with_world`), and the game
   holds a stand-in world that has none of the references scripts made. The question found
   no base for a bought mount, so the move was not taken as riding it. The game now decides
   in its tick, with the played world (`fnv_game` `nvse_jip13.rs`: `jip13_tick` and
   `living_actor`). `Game::player_synced_to` reads no world.
2. **The rider is carried from the mount's character.** The ride's offset now comes from the
   feet of the mount's character, which the physics step carries the rider from
   (`engine/nvf-play/src/ride.rs` `hold_on`, called from the travel branch). Before, it came
   from the mount's place in that stand-in world. A bought mount had no place there, so
   between the scripts' moves the rider was carried at the mount's feet, inside its body.

**Why.** The owner played change 26 on 2026-12-14. Getting on the giant cazador now worked,
but every move forward hit a loading screen. They asked for one more pass, for all the
mounts.

**Evidence.**

- [observed: play log 2026-12-14 18:39 (local time), the Windows build under Proton]
  - Getting on: `ride: the player is on 0xFF0000BE … no travel`. While the cazador stood,
    the sync kept the player at its tail each frame.
  - Each time W was pressed, the frame after the mount began to walk (`plays Forward …
    walks`), the sync's move was taken for a dismount (`ride: the player is put off …`).
    That happened 17 times in 78 seconds: 15 on the cazador, 2 on the mole rat
    (0xFF0000BF). In 13 of them the player was put on the ground, 103 to 119 units below,
    and the next frame's sync move, 104 to 129 units from them, was a travel behind the
    loading screen. In the third, the move taken for a dismount was 0.3 units from the
    frame before's.
  - So change 26's sync test never matched a bought mount. The ride stood on change 25's
    block test, which the tail passes while the cazador stands and fails once it walks.
- [observed: NVForever's own source] The travel branch runs after `with_world` has given
  the played world back. `rt.game.world` is then the world `Runtime::new` made, which has
  no reference a script created: `World::peek` finds only references a world holds, and
  `base_of`'s fallbacks find only the plugins' placed references.
- [observed: `fnvtool script decompile` over UmMountsIII.esp] All four mounts keep their
  rider the same way, each at its own bone:
  - the mole rat at `Bip01 Spine1`;
  - the bighorner at `Bip01 Spine2`;
  - the giant ant at `Bip01 Tail`, 15 units under it;
  - the giant cazador at `Bip01 Tail3`.

  Each skeleton has its bone [observed: `fnvtool nif decode`, the mod's own skeletons and
  the vanilla ones]. So part 1 is the fix for all four.
- [observed: `fnvtool script decompile` over IllyismRideableCreaturesNV.esp] Illyism's
  mounts put the rider 30 units over the mount's place with SetPos, each frame. They ride
  by the block test, over the mount's middle, which holds while it walks. Part 2 was their
  bug too.
- [design] The offset from the mount's character's feet, since the carry reads those feet.

**Checked.**

- `fnv-game`:
  - `jip13::a_rider_kept_at_a_made_mount_is_told_outside_the_played_world` (new). A mount
    made with PlaceAtMe, the player kept at its tail, ticked in the played world. Then the
    question is asked with a stand-in world swapped in, as the engine has it: the rider is
    told, at the tail. Dead, it is not.
  - Change 26's `jip13::a_player_kept_at_a_living_actors_node_rides_it` still passes.
  - All 35 test binaries pass, 3,128 tests (4 ignored): the library 851 (2 ignored),
    integration tests 1,906 (1 ignored), `synthetic` 193 (1 ignored).
- `nvf-play` `ride::tests::the_rider_rides_where_put_on_the_mounts_character` (new). A
  giant cazador's character, and the rider put at its tail: the ride's offset is the
  tail's from the character's feet, and the rider walks with it. A mount with no character
  holds the rider where put. With the other `ride::`, `script_events::`, `script::` and
  `menu::model::` tests, 162 passed (4 ignored).
- Mutation checks. Each fix was taken out in turn, and its test then failed:
  - change 26's question put back (read from the game's world when asked):
    `a_rider_kept_at_a_made_mount_is_told_outside_the_played_world`, which then says no
    rider, as in play;
  - no living-actor check in the tick: both `jip13` tests (a dead actor told as a mount);
  - `hold_on` without the character's feet:
    `the_rider_rides_where_put_on_the_mounts_character`. The offset then comes out zero,
    as in play, where the rider was carried at the mount's feet.
- Clippy at the root and in `engine/`: clean, but for upstream's vendored `gilrs`.

The travel branch runs only in the game, so it is checked through the two functions above,
not on its own.

Played on 2026-12-14 (20:32 local time, the Windows build under Proton). Getting on,
walking, running and turning worked on the giant cazador and the mole rat, with no loading
screen after the first load [observed: the play log]. The owner: "giant cazador and mounts
work now", the other mounts "function great". The cazador's flight did not work: change 28.

### 28. A script's step of a walking actor moves its character, and SetActorGravityMult applies

**What.** Two parts, for Um Mounts III's giant cazador, which flies.

1. **A SetPos that moves a walking actor a step moves its character, and its walk goes on.**
   "Walking" here means that a movement group a script played walks it (change 25). A
   SetPos that moves such an actor 64 units or less (`fnv_game`
   `functions::refs::NUDGE_REACH`) now puts it on the game's `nudged` list, not on its
   `teleported` one. nvforever (`residents.rs` `take_nudged`) then puts its character there
   (`nvf-play` `PhysState::nudge_npc`):
   - its fall starts again from there (vertical speed 0);
   - its pace and its air state are kept, so its walk goes on, in the air too;
   - it is drawn from there.

   A longer SetPos, or one of an actor that no movement group walks, starts its AI again
   from there, as before. Before, every SetPos did that, and that also takes its character
   away (`take_moved`).
2. **SetActorGravityMult changes how an actor falls.** The multiplier a script sets
   (`fnv_game` `GapsState::gravity`) is now a gravity layer on the actor's character, the
   player's too (`engine/nvf-play/src/player.rs` `sync_actor_gravity`). A multiplier of 1,
   or none, takes the layer off. Code mods' own gravity layers stay. Before, the multiplier
   was only stored: a time-to-land estimate read it, and nothing fell slower.

**Why.** The owner played change 27 on 2026-12-14. The mounts worked, but the giant cazador
did not fly, and pressing B made it "freak out".

**Evidence.**

- [observed: `fnvtool script decompile` over UmMountsIII.esp] While the cazador is ridden,
  its script:
  - sets its gravity multiplier to 0.2 while it runs (Shift and W), and to 1 otherwise;
  - while it runs and B (or a pad button) is held, below a height limit, raises it 2 units
    each frame, with a SetPos of its own Z.

  The other three mounts' scripts do neither. Illyism's mounts move only the rider with
  SetPos.
- [observed: play log 2026-12-14 20:32 (local time), the Windows build under Proton]
  - In 42 seconds of riding, the cazador was "put at … by a script (MoveTo): goes on from
    there" 226 times.
  - 177 of these came in five bursts while it ran (`plays FastForward`): 28, 57, 19, 41 and
    32 frames in a row, 0.6 to 3.4 seconds each. Within a burst, each one was at the same
    place and height, within 2 units. So each frame's climb started its AI again and took
    its character away, and it stood shaking where it was.
  - At the first burst: `FF0000BE is in the air with no jump clips`.
  - The other 49 came while it stood and turned (a SetAngle with no walk), as change 25
    left it.
- [observed: NVForever's own source] Before this change, `placed_by_script` (`refs.rs`) put
  every SetPos of an actor other than the player on `teleported`, walking or not.
  `GapsState::gravity` was read only by a time-to-land estimate (`nvse_jip11.rs`).
- [documented: the function list, `schemas/script/functions.json`, from the GECK wiki page
  SetActorGravityMult] A JIP function on a reference, with one float, `gravityMult`.
- [hypothesis] The original's SetPos moves the actor's character and leaves its movement as
  it was.
- [design] The 64-unit reach: a step, not a trip.

**Checked.**

- `fnv-game`:
  - `functions::script_function_audit_fixes` (changed). A walking actor's SetPos 2 units up
    goes on the `nudged` list, at the place it moved to, and not on `teleported`. One 500
    units off still goes on `teleported`.
  - All 35 test binaries pass, 3,129 tests (4 ignored): the library 851 (2 ignored),
    integration tests 1,907 (1 ignored), `synthetic` 193 (1 ignored).
- `nvf-play`, new:
  - `phys::tests::a_scripts_step_moves_an_actors_character_and_keeps_its_walk`. A character
    in the air, running north and falling, is moved 2 units up. Its feet and drawn feet are
    there, its vertical speed is 0, its pace and air state are kept, and its next step goes
    on north. An actor with no character is not moved.
  - `player::tests::an_actors_gravity_multiplier_scales_its_fall`. Two characters fall for
    half a second, one of them at 0.2: it falls 0.2 as far (within 0.03). Back to 1, or
    none, takes the layer off. A code mod's layer stays. A value that is not a number counts
    as none.
  - `player::tests::each_actors_gravity_multiplier_goes_on_its_character`. The sync puts
    each actor's multiplier on its own character, the player's too, and none on an actor
    without one. At 1 again, it takes it off.
  - With the other `phys::`, `player::`, `ride::`, `dropped::`, `script_events::` and
    `menu::model::` tests: 263 passed (1 ignored).
- Mutation checks. Each fix was taken out, and its test then failed. The two `nvf-play`
  ones were taken out in one build, as their tests share no code:
  - every SetPos of a walking actor starting it again, as before:
    `script_function_audit_fixes`;
  - no reach, so every SetPos is a step: `script_function_audit_fixes`;
  - `nudge_npc` without the pace kept:
    `a_scripts_step_moves_an_actors_character_and_keeps_its_walk`;
  - `actor_gravity` doing nothing: both gravity tests.
- Clippy at the root and in `engine/`: clean, but for upstream's vendored `gilrs`.

`take_nudged` runs only in the game, so it is checked through the functions above, not on
its own.

**Played** on 2026-12-14 (22:29): it flies. The owner: "flew cazador, that worked. little
wonky still". [observed: that play log]

- The ride lasted 59 seconds and covered about 31,000 units.
- The script's climbs came in 9 bursts. Every one was a step (`moved a step by a script`),
  and none started the cazador's AI again.
- Its walk clip (16 to 20 units/s) and its run clip (846 to 955 units/s) took turns as the
  bursts began and ended.
- In its last 4 seconds, bloatflies attacked it. It turned alert and calm again 16 times,
  drawing and putting away each time, until they killed it, and the rider was put off.

Which of these looked wonky is not yet known.

**Played** again on 2026-12-15 (19:02). The owner: in the original, the cazador "flew
diagonal upwards when pressing shift + b, it would take off in an upwards arc". Here it
went "very jankily ... upwards one Z axis at a time and then go down from flight wayyyyy
too fast", and "it rapidly descended to the point of killing the cazador". In the
original it "gradually descended". Both are change 31. [observed: that play log]

- It died of a landing: `falls: 0xFF000044 lands from 2362 units: 5720.2 fall damage,
  29.1 dealt, health 0/59, dead`. The fall was counted from the highest point it had
  reached since it last touched the ground, about 9,330, over climbs and glides; it landed
  at about 6,970.
- Its last climb had ended 1.6 seconds before the landing, about 300 units above it.

**Known limits.**

- The climb is the script's own: 2 units a frame, so it is faster at a higher frame rate
  [hypothesis: as in the original, where the script also runs each frame].
- Letting go of Shift or W in the air sets the multiplier back to 1, and the cazador falls
  at full speed. That is the script's own rule [observed: its decompile].

### 29. A created reference's own animation groups play: the portable bed unfolds and folds

**What.** `nvf_play::dropped` draws the references that scripts create (PlaceAtMe, drops).
For one whose model has named sequences (`Forward`, `Backward` …), it now puts on its rig
the marker that script-enabled references get (`nvf_play::script_draw::ScriptDrawnRig`,
`engine/nvf-play/src/dropped.rs`). nvforever's `object_anims` then gives it a `GroupRig`, as
it does a reference a script enabled. So:

- the groups scripts play on it are shown, and `IsAnimPlaying` reads them;
- a group asked for before it was drawn plays from where it would be by now.

The same marker lets its model's own particle systems emit from its rig, as a script-enabled
reference's do (nvforever `particles.rs`).

**Why.** The owner's report, 2026-12-14: the portable bed, set down from the inventory, did
not open up. Using it showed Sleep or Pick up, and picking it up did nothing.

**Evidence.**

- [observed: `fnvtool script decompile` over NVxAnimatedPortableBed.esp]
  - Equipping the bed item takes it from the inventory and places the bed with PlaceAtMe.
  - When it loads, the bed plays its unfold group, Forward.
  - Used while no group plays, it shows the Sleep / Pick up message. Sleep uses it as a bed.
  - Pick up plays its fold group, Backward. While Backward plays, a timer counts to 3
    seconds. Then the item is given back, and the bed is disabled and deleted.
- [observed: `fnvtool nif decode`, PortableBedA.nif] Forward lasts 4 seconds and Backward 3.
  Both play once and hold their end.
- [observed: play log 2026-12-14 00:37 (local time), the Windows build under Proton]
  - The bed set down (0xFF000034) logged `plays Forward (flag 1): not drawn, shown when it
    is`. 3 ms later, `nvf_play::dropped` drew it (`drawn: … portablebeda.nif, 15 shapes`).
    So it was on screen, and `object_anims` never knew: it never opened up, as the owner
    saw.
  - Pick up was chosen four times. Each time: `plays Backward (flag 1): not drawn`, and the
    bed stayed.
  - Sleep: `the player cannot use FF000034: no such reference`. Change 19 fixed this later.
  - The bed the plugin places (0xFD000A74), drawn by render streaming with its rig, did
    both. Sleep laid the player down and opened the sleep menu. Pick up played Backward at
    00:40:55.203, and the bed was deleted 3.08 seconds later.
- [observed: play log 2026-12-14 20:32] With changes 19 to 27 in, the bed set down still
  logs `plays Forward (flag 1): not drawn, shown when it is` when it loads.
- [observed: play log 2026-12-14 18:39] Two more tries on that bed were refused by Fallout 4
  Power Armor Features ("You cannot use this while in Power Armor"). That is the mod's own
  rule.
- [observed: NVForever's own source] `dropped.rs` spawns a node hierarchy for a model with
  script groups, but put no `ScriptDrawnRig` on it. `object_anims` makes a `GroupRig` only
  for what render streaming draws (placed references) and for that marker, and only
  `script_draw.rs` put the marker.

**Checked.**

- `nvf-play`: the `dropped::` tests pass, in change 28's run above.
- Clippy at the root and in `engine/`: clean.
- Not tested on its own: drawing needs a loaded model with a rig. The marker is the one
  `script_draw.rs` puts, with the same fields, and `object_anims` treats the two the same.

**Played** on 2026-12-14 (23:08): the bed set down unfolds, and Pick up gives it back. The
owner: "Bed now unfolds correctly and gets put back in inventory upon selecting pickup".
[observed: that play log] The bed set down (0xFF00002A) logged `drawn (enabled at run
time), plays Forward from 0.03 s as asked while it was not`. Pick up played Backward at
05:11:30.811 (UTC), and the bed was deleted, with "Portable Bed added", 3.48 seconds later.
Its Sleep still did nothing: change 30.

**Known limits.**

- Pick up waits on its 3-second timer while the 3-second fold plays, and the fold's end
  stops `IsAnimPlaying`. The timer won on both beds: the plugin's after 3.08 seconds, the
  bed set down after 3.48 [observed: the play logs above]. Both last 3 seconds, so the order
  could still go the other way [hypothesis].
- Its collision does not follow the unfold: a created reference's collision is not posed by
  its groups. The plugin's bed logs `animated collision bodies follow Forward`; the bed set
  down logs no such line [observed: the play logs above].

### 30. The player uses a bed a script set down: it is looked up in the played world

**What.** `engine/nvforever/src/furniture.rs` (`created_pose`, `drive_player`). Change 19's
look-up of a reference that a script created now reads the played world. The furniture
system takes the simulation (`SimState`) and swaps its world into the script runtime's
game for the read (`nvf_play::script::with_world`), as the drawn actors' systems do
(`creature_pace::on_game`). With no simulation, the runtime's own world is read, as before.

**Since 0.10.0.** Upstream's `furniture::placed_at` reads the simulation's world directly,
and replaced `created_pose` in the merge (see "Moved to 0.10.0"). This change's two tests
now ask `placed_at` and `drive_player`.

**Why.** The owner's report, 2026-12-14: with change 29, the bed set down "unfolds correctly
and gets put back in inventory upon selecting pickup, but the sleep function doesn't let
you sleep in a dropped bed still".

**Evidence.**

- [observed: play log 2026-12-14 23:08 (local time), the Windows build under Proton]
  - The bed set down (0xFF00002A) unfolded and showed its menu. Sleep was chosen nine times.
    Each time: `the player uses furniture FF00002A (a script's Activate)`, then `the player
    cannot use FF00002A: no such reference`.
  - The bed the plugin places (0xFD0009FA), in the same session, laid the player down and
    opened the sleep menu.
- [observed: NVForever's own source]
  - Outside the scripts' own frame, the script runtime's game holds a stand-in world.
    `with_world` swaps the played world in only while scripts run.
  - The player's use of furniture is started after the scripts' frame
    (`nvforever::furniture::drive_player`). So change 19 read the stand-in, which has none
    of the references that scripts made. Change 27 met the same stand-in.
  - Change 19's test made its bed in the runtime's own world, so it never met the stand-in.

**Checked.**

- `nvforever`, changed: `furniture::tests::a_created_bed_has_a_pose_for_the_plan`. It now
  also asks outside the scripts' frame:
  - the stand-in world alone does not have the bed;
  - with the simulation, the bed's base, place, turn and scale are found;
  - each world is back in its place afterwards.
- `nvforever`, new: `furniture::tests::the_player_finds_a_bed_a_script_set_down`. It runs
  the furniture system itself (`drive_player`) as in play: the bed is in the played world,
  and the runtime holds the stand-in. The plan gets past the bed's place to the next check.
  That check is "not furniture" here, because the fixture loads no furniture records.
  Before, it stopped at "no such reference".
- All 11 `furniture::` tests pass, these two among them.
- Mutation checks. Each fix was taken out, and its test then failed. Both were built
  once, each switched on at run time:
  - `drive_player` passing no simulation: the new system test fails ("no such reference");
    the helper's test still passes, so the system test is what covers the wiring;
  - `created_pose` not swapping the played world in: both tests fail.

  With neither switched on, both pass. The file was then put back byte for byte as it was
  when all 11 passed.
- Clippy at the root and in `engine/`: clean, but for upstream's vendored `gilrs`.

**Played** on 2026-12-15: it works. The owner: "I confirmed the portable bed is working
now."

**Known limits.**

- Past the bed's place, the plan takes the path that any bed takes: its furniture record,
  then its model's markers. The plugin's own bed took that path in the same session and
  slept [observed]. The bed set down is placed by the item's script from that plugin's
  records [hypothesis: the same checks pass for it].

### 31. The giant cazador climbs ahead and glides down: a script's step moves by, and a fall counts its gravity

**What.** Three parts, for Um Mounts III's giant cazador (change 28).

1. **A script's step moves the actor's character by the step.** It used to move it to
   where the SetPos put the actor. `fnv_game`'s `nudged` list now holds how far each step
   moved the actor (x, y, z), with a frame's steps added up (`functions::refs`
   `placed_by_script`). Steps that add up past the 64-unit reach before they are taken
   count as a move, as one SetPos that far does. `nvf-play` `PhysState::nudge_npc` moves
   the character that far from where it is:
   - its pace and air state are kept, as before;
   - its drawn start (its feet before the last physics step) moves as far, so it is
     drawn on smoothly from where it was drawn.
2. **A script's step measures the actor's fall from there.** `nudge_npc` now also
   restarts the actor's fall in the fall tracker (`nvf_play::falls::Falls::forget`), as
   for any character put somewhere in mid-air. Before, only its vertical speed started
   again. The tracker counts a jump of more than 50 units as a placement, so a 2-unit step
   was not one, and a landing counted from the top of the whole flight.
3. **A fall counts at the gravity it was fallen at.** Each physics step of a fall adds its
   drop times the character's gravity multiplier (`Falls::step_under`, from the player's
   and the NPCs' steps in `player.rs`). A fall at 0.2 counts a fifth of its height. At 1
   (every character without a multiplier), the height alone, exactly as before.

nvforever (`residents.rs` `take_nudged`) passes the fall tracker to `nudge_npc`. Its log
now gives each burst of steps' first step, as how far and to where, and at its end how far
the steps moved the actor in all.

**Why.** The owner's report on change 28, played on 2026-12-15: the climb went straight up
in jerks, and the cazador came down too fast and died of the landing. In the original it
took off in an upward arc and came down gradually (change 28, "Played" again).

**Evidence.**

- [observed: play log 2026-12-14 22:29] In a 4-second climb, the step went to
  (-51398, -21432, 6738). At its death 4 seconds later, its character was at
  (-51398, -21432, 6940), "walking at 1909 units/s": the same x and y. Between climbs it
  covered about 1,590 units a second. In an 11-second climb it covered about 305 units in
  all.
- [observed: NVForever's own source] A movement group's walk stores the actor's position
  from its character when the AI walks it (`fnv_ai` `carry.rs`, through `residents.rs`
  `walk_by`); the physics steps then move the character on. So the script's GetPos read a
  place up to a frame behind, and each frame's SetPos put the character back there.
- [observed: the same log] Its glides fell as from rest at 0.2 of the world's gravity:
  about 1,360 units in 4.5 seconds, against 1,384 predicted.
- [observed: play log 2026-12-15 19:02] The landing that killed it was counted from the
  highest point of its flight, over climbs and glides, 2,362 units above it (change 28,
  "Played" again).
- [observed: its decompiled script] B raises the cazador only while it runs (Shift and W),
  so its run goes on under each step.
- [design: physics.md §6.12, `falls.rs`'s module notes] A character put somewhere in
  mid-air falls from there.
- [hypothesis] The original measures a fall by how fast it lands, or as if. In the
  original, the cazador glided down at 0.2 and lived (the owner's report). At full gravity
  the two measures agree, so the measured falls (captures `sw_fall_breath` and `o6_00`)
  still fit.

**Checked.**

- `fnv-game`, changed: `functions::script_function_audit_fixes`.
  - A walking actor's SetPos 2 units up goes on the `nudged` list as (0, 0, 2), not as a
    place.
  - Two steps in one frame add up, to (-3, 0, 2).
  - Twenty steps of 3 not yet taken are steps. One more of 5 takes them past the reach,
    and it is a move.
  - A SetPos 500 units off is a move, and the frame's step goes with it.
  - All 35 test binaries pass, 3,129 tests (4 ignored).
- `nvf-play`, changed:
  `phys::tests::a_scripts_step_moves_an_actors_character_and_keeps_its_walk`. A character
  in the air, running north, is moved 2 units up. Its fall so far began at 9000.
  - Its feet are 2 units above where they were, and its drawn start 2 units above where it
    was drawn.
  - Its vertical speed is 0, and its pace and air state are kept.
  - Its landing 500 units lower counts 502, from where the step put it.
  - Its next step goes on north. An actor with no character is not moved.
- `nvf-play`, new:
  - `phys::tests::a_scripts_steps_up_each_frame_climb_ahead`. Two characters run north at
    1,909 units a second in the air, at 0.2 gravity, for a second. One is stepped up 2
    units each frame. It goes as far north as the other, within a unit, and ends over 100
    units higher.
  - `falls::tests::a_fall_counts_at_the_gravity_it_was_fallen_at`. The cazador's 2,362-unit
    glide at 0.2 counts 472.4. At 1 it counts 2,362 exactly. Half at 0.2 and half at 1
    counts 1,200. Up at 0.2 and then down counts a fifth from the top. ResetFallTime and a
    placement in mid-air start the count again. At 2, it counts twice the height.
  - `player::tests::an_actor_falling_at_less_gravity_lands_as_from_less_height`. Through
    the NPCs' physics step (`move_npcs`), two actors fall 2,000 units onto terrain. The one
    at 1 lands as from the whole height, and the one at 0.2 as from a fifth of it, within
    half a unit.
  - With the other `falls::`, `phys::`, `player::`, `save::`, `ride::`, `dropped::`,
    `script_events::` and `menu::model::` tests: 319 passed (4 ignored).
- Mutation checks. Each part was taken out, and a test then failed. Each crate was built
  once, with each mutation switched on at run time:
  - `fnv-game`: the step kept as where to, not how far; the reach checked on each step
    alone, not on the steps added up; a move leaving the frame's step in place. Each fails
    `script_function_audit_fixes`.
  - `nvf-play`, `nudge_npc`: the character moved to the step, not by it (both `phys::`
    tests fail); its drawn start put at its new feet, as before (the first fails); its fall
    not started again (the first fails, its landing counting 4,500).
  - `nvf-play`, `falls.rs`: no gravity in the count (the `falls::` test and the `player::`
    one fail); the count not started again at a new top; ResetFallTime leaving it (the
    `falls::` test fails).
  - `nvf-play`, `player.rs`: the NPCs' steps passing 1 for the gravity (the `player::` test
    fails).

  With none switched on, all pass. The four files were then put back byte for byte as
  they were when all passed. One line changed after that: the fall tracker's new log line
  was limited to drops of 100 units or more (`EASED_NOTE`), which changes no count. The
  tests above were then run again, and pass.
- Clippy at the root and in `engine/`: clean, but for upstream's vendored `gilrs`. The
  engine's run also checks `nvforever`, with `residents.rs`.

`take_nudged` and the player's own step run only in the game, so they have no test of
their own. The player's step passes its gravity to the fall tracker as the NPCs' step does;
the `player::` test covers the NPCs' line, not the player's.

**Played** on 2026-12-15 (21:07): it works. The owner: "the cazador works now".
[observed: play log `nvforever-20261216-030703-1756.log`]
- Its climbs ran from 1 to 187 frames of steps, up to 374 units each.
- No landing dealt it fall damage. The two that came down 100 units or more counted 484
  and 288.

**Known limits.**

- The climb stays the script's: 2 units a frame. At the 38 frames a second of the 22:29
  log, it rises about 76 units a second while it runs about 1,909 ahead, a climb of about
  2 degrees. The original's frame rate set its own climb.
- Letting go of Shift or W in the air still sets the multiplier back to 1, by the script's
  rule. The cazador then falls at full speed, and a long fall at full gravity still hurts
  or kills it.
- A long glide still hurts. From about 3,000 units up at 0.2, the fall counts 600, where
  damage starts. From about 5,000 it counts 1,000, about 495 damage of its 800.
- Its health, open [observed: three play logs]. It loses far more than the hits the log
  shows:
  - 19:02: the HUD read 97 % (775 of 800) 7 seconds before the first bloatfly opened
    fire. The first hit, 2.4 seconds after, left 29.
  - 22:29 (back from an autosave): the first hit, 2.5 seconds after they opened fire, left
    58. Between the next two hits it fell from 54 to 3.
  - 21:07 (change 31 played): the HUD read 7 % before any hit. A hit of 1.7 then took it
    from 51 to 26.

  After the first hit its maximum reads 59, where its record (CREA DATA) says 800. In the
  19:02 and 22:29 windows Critical Damage Overhaul's scripts fail each frame
  ("getequippedobject called on no reference"). Not looked into yet.

### 32. MCM's slider window takes the mouse: a hotrect that asks for the pointer is a target

**What.** `crates/fnv-ui/src/input.rs` (`takes_pointer_untargeted`, `hit_candidates_in`,
`event_tile`). The pointer now also takes a `<hotrect>` that has no `target` trait at all,
when it asks for the pointer: it has a `clicksound`, a `mouseoversound` or `draggable`.
- Such a hotrect takes the click itself, and its children stay as they are. A hotrect whose
  `target` is true makes its children targets too, but nothing says one without a `target`
  does.
- A hotrect whose `target` is 0, a hidden one and one that asks for nothing are not
  pointer targets, as before.
- The keys (`_PCButton_*`) already took any hotrect with no `target`, and still do.

**Why.** The owner's report, 2026-12-15: in MCM, the sliders of Fallout 4 Power Armor
Features (for example the super jump's percentages) "function but don't allow you to press
accept to accept numerical changes".

**Evidence.**

- [observed: play log 2026-12-15 21:07, `nvforever-20261216-030703-1756.log`] In two
  slider windows of MCM, the meter's arrows took 9 clicks (`MCM_Scale/Meter1_ArrowR`,
  `ArrowR2`, `ArrowL2`). The other 8 clicks, made while the window was open, landed on the
  window's background (`MCM_BG/MCM_BG_1`). None reached the Accept button.
- [observed: The Mod Configuration Menu 1.5, `menus\prefabs\MCM\Scale.xml`] The slider
  window's Accept, Cancel and Default buttons are hotrects with a click sound and no
  `target`. The meter's arrows have `target` true, and so does the background image under
  the window. The window reads each button's `clicked`. Its meters' drag bars are
  `draggable` hotrects with no `target` either.
- [observed: MCM Extender 1.6.3's UIO list and user-defined functions] It hides each
  button's own label and draws its own inside the button, and gives the buttons click and
  mouse-over sounds. It sets no `target`. MCM's own script text in its ESP sets none either.
- [observed: NVForever's own source] The pointer took a tile only when its own `target` was
  true or a target hotrect was above it (`hit_candidates_in`). A hotrect with no `target`
  took the keys (`Pointer::takes_pc_key`), not the pointer.
- [observed: `fnvtool ui tree` over the menu files as installed, the game's with the loose
  MCM, lStewieAl and JIP LN files: 50 of the 55, the four caravan menus and `globals.xml`
  giving no tree] 85 of the 663 hotrects have no `target`. 16 of
  those are shown and have a size, and 13 of these are made for input: an `id`, a click
  sound or `wheelable` (the SPECIAL book's and the Love Tester's pages, the lockpick's area,
  the save and load lists).
- [hypothesis] The original makes a hotrect with no `target` a target. Mouse clicks on
  MCM's Accept work in the original, and nothing else makes that button a target.
- [design] Only hotrects that ask for the pointer. Of the 16 above, the hacking cursor
  (an `id` only) would have covered a target under it, the terminal's background. None of
  those with a click or mouse-over sound or `draggable` covers one. A box that only lays
  out its children, or one a menu's own code works (the hacking cursor, the SPECIAL book's
  page), stays out of the pointer's way. `wheelable` alone does not count: nothing in
  NVForever reads it, and the lists that have it are worked by their menus' own code.

**Checked.**

- `fnv-ui`, new: `input::tests::an_untargeted_hotrect_that_asks_for_the_pointer_takes_it`.
  A window over a target background holds six hotrects with no `target`.
  - Accept (a click sound) takes the pointer, on its label too, and by the `locus` rule the
    start menu's Mods page is hit by.
  - A click on it sets its `clicked`, and the window's trait that copies it reads 1.
  - One with a mouse-over sound and one `draggable` take the pointer.
  - One that asks for nothing, one whose `target` is 0 and a hidden one leave it to the
    background.
- `fnv-ui`: all 190 tests pass, in 3 test binaries, the 29 `input::` tests among them.
- `fnv-game`, which uses `fnv-ui`: all 35 test binaries pass, 3,129 tests (4 ignored).
- `nvf-play`, its whole library, with every menu's tile tests: 4,034 passed (9 ignored).
  29 failed, all in `tool_kit::`, at a debug-only assertion inside egui's `epaint` (a batch
  of texture updates dropped unapplied). `tool_kit` uses nothing from `fnv-ui`.
- Mutation checks, each switched on at run time in one build. Each fails the new test:
  - the hit test without the new rule;
  - `event_tile` without it, so the hit has no tile to take its event;
  - every hotrect with no `target` taken, asking or not (the layout box takes the click);
  - a `target` of 0 not respected;
  - only a click sound counting (the mouse-over one is missed).

  With none switched on, it passes. The file was then put back byte for byte.
- Clippy at the root and in `engine/`: clean, but for upstream's vendored `gilrs`.

**Known limits.**

- Not yet played.
- Dragging a meter still does nothing: nothing in NVForever moves a `draggable` tile or
  sets its `dragx`. MCM reads the drag only through `dragx`, so a click on the meter changes
  no value. The meter now lights up under the pointer, as its file asks.
- The rule is a hypothesis about the original, limited by design. A hotrect with no
  `target` and only an `id` or `wheelable` still takes no pointer.

### 33. Helmet Overlay: its config is read from its mod folder, and its picks last over the load

**What.** Two changes in `fnv-game`, and a fix to the owner's install.

- `crates/fnv-game/src/mod_files.rs` (`ModFiles::read_root`). A path under the game's folder
  that starts with `Data\` is now read from the Data the game sees. That is, in order:
  this session's Data write; then NVForever's layer, the game's Data and a Mod Organizer 2
  merge's mod folders (`read_loose`). Before, only the game's own folder on disk was looked
  in. Loose files only, never a file inside an archive. NVForever's own copy (its layer's
  `GameRoot`) still comes first.
  - The same reader serves `ReadArrayFromFile`, `ReadStringFromFile`, `RunBatchScript`,
    ppNVSE's `pReadFile` and SUP's INI readers.
  - It also gives the old text that `WriteStringToFile`, `WriteArrayToFile`, `pWriteFile`
    and `DumpFormList` append to.
- `crates/fnv-game/src/game.rs` (`Session`, `take_session`, `put_session`). JIP's temporary
  variables (`*` names: aux variables, RefMaps, ShowOff's string maps) now come over a load
  with the session, as the event handlers do. Those that a created (`0xFF`) reference owns
  or keys stay behind. `fnv-script` re-exports `JipStores` for this.
- The owner's install, not part of the patch. Helmet Overlay's installer is a C# script
  (`fomod/script.cs`), and Mod Organizer 2 installed the archive's `core` folder as it is.
  With the owner's leave (2026-12-16), what the installer does was copied into the mod
  folder; nothing was moved or deleted:
  - the Medium (2K) overlays to `textures\Helmet Overlay\interface\hud\` (87 files,
    `visor\` too);
  - `configs\default.txt` to `Helmet Overlay\default.txt`;
  - its default INI to `config\Helmet Overlay.ini`.

**Why.** The owner's request, 2026-12-16: make Helmet Overlay work. In the play of
2026-12-16 (23:24), the T-45d Power Helmet was put on three times, and no overlay showed.

**Evidence.**

- [observed: Helmet Overlay 1.10's archive and installer, read as text] The archive holds
  the overlays in three sizes (`core\overlays\s`, `m`, `l`) and the config in
  `core\configs`. The installer puts one size in `textures\Helmet Overlay\interface\hud\`
  (Medium is checked by default, for 1080p) and the configs in `Data\Helmet Overlay\`, and
  writes `config\Helmet Overlay.ini`. The installed folder held `core`'s content as it is:
  all three sizes, with `configs` and `overlays` at its top.
- [observed: the plugin's script source] The mod sets itself up once a launch, at the main
  menu (`MenuMode 4`, GetGameRestarted):
  - It lists `Helmet Overlay\*.txt` under Data and reads each with `ReadArrayFromFile`, as
    `data\Helmet Overlay\<name>`.
  - It keeps each row's overlay and visor texture on that headwear's base form, in
    temporary (`*`) aux variables.
  - After every load, and on each equip, it reads them back to set the HUD tile's texture.
- [observed: `fnvtool ext report` and `script stubs` over FalloutNV.esm and the plugin] All
  17 units compile from source. No function is unknown, and none is a stub.
- [observed: NVForever's source] `read_root` looked only in NVForever's `GameRoot` layer
  and in the game's own folder on disk. Under Mod Organizer 2, the config is only in the
  mod folder, which the play build reads through its index (`Roots::hosted_from`).
  `read_root_bytes`, the JSON readers' twin, already read `Data\...` through the Data roots.
- [observed: NVForever's source] A load builds a new game from the save. `jip_temp` is not
  saved (`#[serde(skip)]`), and `take_session` did not carry it. The play build runs the
  start menu's frames (`MenuMode 4` among them) before it reads the save. So the mod's
  variables, set in those frames, were gone after the load.
- [observed: `tools/capture/jip_probes.py`, sets N12] The rule in `ext-save.md` §7 that
  "`*` names come back empty" came from a save made in one launch and read in the next:
  `save-set` ends with `save nvfprobe` and quits, and `save-read` runs on that save. It does
  not say what a load within one launch does.
- [hypothesis] In the original, temporary variables last for the launch, across loads.
  Helmet Overlay sets them only at the main menu, before any load, and reads them after
  each load, and it works in the original.
- [design] A created reference's temporary variables stay behind, as the session's
  handler filters and inserted nodes (`jippp_nodes`) do.
- [design] A `Data\...` path reads loose files only. The game opens the path as a file,
  and a file opened that way does not see into an archive.

**Checked.**

- `fnv-game` `mo2_mod_files`, a test binary of its own. Its tests now hold a lock, because
  the roots are process-wide.
  - New: `game_folder_data_paths_read_a_merges_loose_files`. Over a stand-in Mod
    Organizer 2 merge, the loader's steps list `default.txt` and not the `.ini`. They read
    its two rows (form, overlay, visor, breathing) and keep the overlay's path on the form,
    which reads back as `Helmet Overlay\interface\hud\t45d.dds`.
  - In the same test, `ReadStringFromFile` and `pReadFile` read the file too, in any case
    and with either slash. A file inside an archive, and a path without `Data\`, read as
    missing. The game's own Data is read in any case. NVForever's `GameRoot` copy comes
    first.
  - New: `a_data_file_written_this_session_is_read_through_the_game_folder`. A
    `pWriteFileAlt` Data write, made with no folder to write to, is read back by
    `ReadStringFromFile "data\..."`, and nothing goes to disk.
- `fnv-game` integration, `title_menu_group`:
  - New: `menumode4_temporary_aux_variables_last_across_a_cold_load`. A `MenuMode 4` block
    sets a temporary and a saved variable. Then the start menu's frames run, the save is
    restored and the session put back. The plugin's own function reads the temporary one,
    and the saved one is the save's (empty). A created reference's variable and its RefMap
    key stay behind.
  - Changed, upstream's `cold_load_session_preserves_jip_handlers_and_base_field_overrides`,
    step 4: the temporary `*_NumFiles` set before the load reads 42, not 0. Step 5 is
    unchanged: a fresh restore without the session has none.
- Changed, two more of upstream's tests that count calls in temporary variables and read
  the counts after the load as starting from 0. They now read what each one adds after
  the load:
  - `showoff_combat_events::...session_lifecycle`: the flushed `SetEventHandlerAlt`
    handler adds nothing, and the classic one adds one.
  - `jip_callback_clock_tests::load_removes_flag_eight_...`: the flag-8 callback, which
    the load removes, adds nothing to its 12, and the kept one adds one.
- `fnv-game`: all 35 test binaries pass, 3,132 tests (4 ignored).
- `nvf-play`: `save::`, `script::` and `script_input::` 117 passed (7 ignored).
- Clippy at the root and in `engine/`: clean, but for upstream's vendored `gilrs`.
- Mutation checks, each switched on at run time in one build. With none switched on, the
  tests pass; each of these fails one:
  - `read_root`: the old code (no `Data\` route); archives read too; the merge before
    NVForever's own copy; this session's Data write not read; and every path taken as under
    Data.
  - The session: not carried; created references' variables kept; their RefMap keys kept.

  Both files were then put back byte for byte.
- `fnv-script`: all 304 tests pass, in 18 binaries.
- The owner's install: all 266 rows of the config name an overlay and a visor texture that
  are now there.

**Known limits.**

- Not yet played.
- The overlay shows in first person only. That is the mod's own rule, unless its INI's
  `bAllowInThirdPerson` is 1.
- Temporary variables set while playing still do not come over a load. NVForever starts
  a new run to load a save while playing, and only that run's start-menu frames come
  before the save. In the original they would last for the launch.
- Other mods whose installer is a C# script may sit in Mod Organizer 2 as their archives
  have them. The engine cannot see that.

### 34. A mod's interface pictures keep their look under Menu Font Sharp

**What.** `engine/nvf-play/src/interface_mods.rs` (new), wired in `pause.rs` (a `Startup`
system) and `vector_font.rs` (`follow_menu_font`).

- At start, `interface_mods::detect` looks at the copy the game reads of each file that
  Sharp's vector lines stand in for:
  - the shared atlas index and the sheets it names;
  - the HUD's pictures read through the atlas (`ATLAS_PICTURES`, 9);
  - the pictures read from their own files (`OWN_FILES`, 13).
- If any copy is a mod's, the HUD, the menus and the minigames keep the game's pictures and
  font, whatever the Menu Font row says. A mod's copy is a loose file, or one in an archive
  the game does not ship (`fnv_vfs::is_game_archive`). One log line names the file and the
  mod.
- The main and pause menus and Quick Loot still follow the row, as before 0.10.0.

**Why.** The owner's report, 2026-12-17: since 0.10.0, Desert Ranger Interface no longer
shows.

**Evidence.**

- [observed: upstream's history] #5223 (0.10.0) made Sharp draw the HUD, the menus and the
  minigames as well, in Roboto Condensed, with vector lines in place of the game's pictures
  (`vector_hud`, `vector_menu`; `docs/design/sharp-interface.md`). Before that, Sharp drew
  only the main and pause menus and Quick Loot.
- [observed: the owner's 0.10.0 runs of 2026-12-17] The log says the HUD, menus and
  minigames are drawn in the sharp (Roboto Condensed) font.
- [observed: the mod's files; `fnvtool vfs mods --path`] Desert Ranger Interface ships the
  shared sheet `textures\interface\interfaceshared0.dds` at 4096 texels, and the HUD's
  radiation bracket, compass ticks and grenade ring as files of their own. The sheet the
  game reads is the mod's.
- [observed: `fnvtool bsa list` of `Fallout - Textures2.bsa`] The base game ships each of
  the `OWN_FILES` pictures on its own as well as in the shared sheet.
- [design] A mod that restyles those pictures asks for the game's look; a mod's own new
  pictures (a widget's), item icons and the Pip-Boy are left alone.

**Checked.**

- `nvf-play` `interface_mods::tests`, 12 new tests: the base game gives every file; a
  mod's sheet, loose or in its archive, a mod's index or another sheet it names, and a
  mod's own file of a HUD picture each restyle the interface; an atlas picture's own file
  counts only when the index lacks it; a mod's other pictures leave the sharp lines; the
  row is followed unless a mod gives the pictures; the lists name the files the screens
  read; a mod folder's sheet is found and named at start; a loose file in the game's Data
  is named by its path; without a mod's pictures nothing is kept; at Sharp the screens keep
  the game's look with a mod's pictures.
- Mutation checks, 11 (each of the rule's parts taken out in turn): each makes a test
  fail. The files were put back byte for byte.
- Clippy in `engine/`: clean, but for upstream's vendored `gilrs`.

**Known limits.**

- Not yet played.
- With such a mod, the Box Background and Subtitle Position rows change nothing: they act
  on the sharp screens only.

### 35. The base game's hit getters read the hit being handled

**What.** `crates/fnv-game/src/combat.rs` (`Game::hit`). The hit's record (`last_hit`:
attacker, weapon, location, critical, explosion) is now kept on the target before the hit
handlers run, as a corpse's hit already was (`corpse_hit`), and again after the damage, as
before.

**Why.** The owner's report, 2026-12-17: Live Dismemberment and Critical Damage Overhaul
work poorly. Both read the base game's `GetHitLocation` inside their hit handler, and
Critical Damage Overhaul reads `GetLastHitCritical` there too. NVForever gave them the
previous hit's answers: the first hit read none, and each later one read the hit before
it.

**Evidence.**

- [documented: GetHitLocation, "it works in the event handlers"; jip-hit-info.md §5, the
  getters read the record of the firing in progress] JIP's own getters already read the
  hit in progress (`rec`).
- [observed: NVForever's source] `last_hit` was written after the handlers had run; the
  getters read `last_hit`.
- [observed: the plugins' script source] Both mods register a hit handler and read the
  location in it, to choose what happens to the limb that was hit.

**Checked.**

- `fnv-game` `jip_combat_events`, new
  `hit_handlers_read_the_hit_in_progress_from_the_base_getters`: a JIP hit handler and an
  xNVSE `OnHit` handler record what the base getters read. Two shots, a critical one to
  location 7 and a plain one to 3: the JIP handler reads 7 and critical 1, then 3 and 0;
  the xNVSE handler reads 7, then 3; the target reads 3 afterwards.
- Mutation check: without the early record, the test fails.

**Known limits.** Not yet played.

### 36. An effect script's GameMode block runs each frame of the effect

**What.** `crates/fnv-game/src/game.rs`.

- `update_effects`: after an active effect's `ScriptEffectUpdate` block, its script's
  `GameMode` block runs too, each frame of the effect.
- `effect_event_at`: `GetSecondsPassed` counts its per-frame run from the
  `ScriptEffectUpdate` block, or from the `GameMode` block in a script that has no
  `ScriptEffectUpdate`.

**Why.** Critical Damage Overhaul, Live Dismemberment and Legendary NPCs keep their
per-frame work in their effect scripts' `GameMode` blocks. NVForever never ran those blocks, so the effects started and then did nothing.

**Evidence.**

- [observed: the plugins' script source] Those effect scripts have `GameMode` blocks; the
  base game's masters have none.
- [hypothesis, fit to the mods' design] In the original, an effect script's `GameMode`
  block runs each frame while the effect is on, after its `ScriptEffectUpdate`. Three mods
  of the list are written for that.

**Checked.**

- `fnv-game` `effect_updates`, new
  `effect_scripts_run_their_game_mode_block_each_frame_after_the_update`: one effect
  script marks its update and then its `GameMode` block, frame by frame (1, 2, 3 then 4,
  5, 6); one with only a `GameMode` block reads `GetSecondsPassed` as one frame's time
  (within a quarter frame: the clock steps in 1/64 s).
- Mutation checks: without the `GameMode` call, and with the old per-frame rule, the test
  fails.

**Known limits.** Not yet played. Whether the original runs the block before or after the
update in a frame is not known; nothing in the list depends on it.

### 37. A Let that calls on an empty reference is skipped, and the script goes on

**What.** `crates/fnv-script/src/vm.rs` (the `Let` / `Eval` arm). Outside strict mode, a
`Let` whose expression calls a function on an empty reference (`VmError::NoReference`) is
skipped, as the other errors of a `Let` already were, and the script goes on with its
next line. Any other statement that does so still stops the script.

**Why.** The owner's play logs of 2026-12-17 and 18: Critical Damage Overhaul stopped tens
of thousands of times on `GetEquippedObject` and about 90 times on `GetBaseForm` on no
reference. Its melee branches come after a `Let` that reads the base form of the hit's
projectile, and a melee hit has none, so those branches never ran.

**Evidence.**

- [documented: NVSE Error] An error in a `Let` is reported against the `Let` command, and
  the script carries on.
- [observed: the owner's logs] The stops, by function and count.
- [observed: upstream's tests] A bare call line on an empty reference, and a
  `SetFunctionValue` line, still stop the script (`null_call_context`, `string_settings`,
  `small_libs`): a first version that skipped every `Eval` made four of them fail, so the
  skip is for `Let` only.

**Checked.**

- `fnv-script` `compile`, new
  `a_let_calling_on_no_reference_is_skipped_and_the_script_goes_on`: the line after such a
  `Let` runs; in strict mode the script stops; a bare call line and a `SetFunctionValue`
  line on an empty reference still stop it.
- Upstream's four tests above pass.
- Mutation checks: with the skip taken out, and with it taken to every statement, the test
  fails.

**Known limits.** Not yet played.

### 38. `Flee` is ForceFlee

**What.** `schemas/script/functions.json`: the ForceFlee row gets the spelling `Flee`
(`observed_spellings`).

**Why.** Agonize and HumanizeBrutalize write `Flee`. NVForever's compiler did not know the
word, so the whole script ran from its compiled bytes, in which the engine cannot read
extender expressions. New Vegas Bounties III writes it too.

**Evidence.**

- [observed: `fnvtool script decompile` of Agonize.esp's compiled bytes] The line reads
  `forceflee` (opcode 0x10F5) where the source says `Flee`: the GECK took the word for
  ForceFlee.
- [observed: `fnvtool ext report`, 2026-12-17] Those two units were two of the four that
  kept their bytes, each with that one error.

**Checked.**

- `fnv-script` `compile`, new `flee_is_force_flee`: the table finds `flee` as 0x10F5, and
  a script with a `flee` line compiles with no errors to a call of that opcode.
- Mutation check: without the spelling, the test fails.

**Known limits.** None known.

### 39. `Console` takes format values

**What.**

- `crates/fnv-script/src/compile/gen/x.rs` (`FORMAT_EX`): `Console` keeps the values that
  follow its string, as the `…Ex` setters do. Before, they were dropped with a
  `surplus_arguments` warning.
- `crates/fnv-script/src/vm.rs` (`ext_function`): `Console "line" values…` runs the line
  that the string makes with the values. With the line alone it is as before.

**Why.** Stealth Takedown Framework sets and undoes its slow motion with `Console`, a
format string and one value, in three places. The value was dropped, so the slow motion
was never set or undone.

**Evidence.**

- [observed: the compile warnings over the list's 262 Script Runner and UDF files] Those
  three lines are the only `Console` calls that pass values; each drops one.
- [documented: String Formatting] A format string takes up to 20 values.
- [hypothesis, fit to Stealth Takedown Framework] lutana's `Console` formats its line.

**Checked.**

- `fnv-game` `synthetic`, new `script_console_formats_its_line_with_the_values_after_it`:
  a formatted `set` line sets a global to 7; a formatted `sgtm` line sets the time
  multiplier to 0.25; the line alone sets it back to 1. The other 12 `script_console`
  tests pass.
- Mutation checks: without the VM's formatting, and without `Console` in `FORMAT_EX`, the
  test fails.

**Known limits.** Not yet played.

### 40. A calling reference stands for the activator, water or container a function takes

**What.**

- `crates/fnv-game/src/nvse_plugins.rs`:
  - `GetActivatorWaterType`, `GetActivatorSoundActivate` and `GetActivatorSoundLooping`
    read the calling reference's base when no form is given (and a reference's base when
    one is). A placeable water's water is its DNAM's `water`.
  - `SetActivatorWaterType` sets the calling reference's base when no activator is given,
    and a placeable water's DNAM `water`.
- `crates/fnv-game/src/nvse_gaps.rs`: `BaseAddItem` and `BaseRemoveItem` change the
  calling reference's base container when no base is given, as `BaseAddItemHealth`
  already did.
- `crates/fnv-game/src/data.rs` (`FIELD_SIGS`): placeable water (`PWAT`) keeps its fields,
  so the getter can read them.

**Why.** Bottle the Water asks the reference at the crosshair for its water with no
argument. NVForever answered none, so the mod never saw a water source.

**Evidence.**

- [documented: the catalogue's rows] Each of these functions has a calling reference, and
  the activator, placeable water or base container is optional.
- [observed: the plugin's script source] Bottle the Water calls the getter on the
  crosshair's reference with no argument, for activators and placeable water.
- [observed: the schema, xEdit's PWAT] A placeable water keeps its water in DNAM's second
  field, not in WNAM.
- [observed: a sweep of the catalogue against the code] Of the 200 catalogue functions
  that have a calling reference and an optional form parameter, every one whose code was
  found was read: only these five ignored the calling reference. The rest read it already,
  through helpers such as `nvse::call`'s `item`.

**Checked.**

- `fnv-game` `crosshair_water`, new
  `activator_water_sounds_and_base_items_read_the_calling_references_base`, on a plugin of
  its own:
  - the argument, as before; the calling reference, written on it or the script's own;
  - the sounds; an activator without water reads none; an argument wins;
  - a placeable water by reference and by base;
  - the setter on the calling reference's base, read back;
  - `BaseAddItem` then `BaseRemoveItem` on a container reference.
- Upstream's crosshair water test passes.
- Mutation checks (five: each getter or setter without the calling reference, without the
  DNAM read, and without `PWAT` in `FIELD_SIGS`): see "On 0.10.0 at 35e88d78f, checked".

**Known limits.**

- Not yet played.
- Bottle the Water at open water still does nothing. `GetCrosshairWater` finds only an
  activator's water, and the play build drinks only from activators: open water surfaces
  are not looked at.
- `BaseRemoveItem`'s catalogue row lists the base as needed; taking the calling
  reference's when it is missing is a [hypothesis].

## Moved to the nightly (2026-12-13)

The base moved from `fed199e` (2026-12-11) to upstream `main` at `82dd533` (2026-12-13,
288 commits later, still version 0.9.2). `nvu-f.patch` applied with one conflict, in
`engine/nvf-play/src/save.rs` `read_for_load`: upstream added the repair of number fields
saved as `null` (#7649) where change 1 split the function for packed load orders. Both are
kept: `read_for_load_packed` reads with the repair.

Upstream's own code at `82dd533` did not build its tests: #7684 added an argument to
`nvforever` `codemod_projectiles::spawn_projectile_visual` and its test did not pass it.
The test passes `None` for it here; nothing else changed.

## Moved to 0.10.0 (2026-12-17)

The base moved from `82dd533` (2026-12-13, version 0.9.2) to upstream `main` at `055c39e`
(2026-12-16, 1,266 commits later, version 0.10.0). It was merged, not rebased, so the
branch keeps its history and the fork takes it without a forced push. Seventeen files
conflicted, in 28 places. Most kept both sides:

- `By` (`nvf-play` `combat.rs`): upstream's `vats_weakpoint` beside changes 22 and 23's
  `not_actor` and `for_player`. A projectile's hit takes upstream's VATS weak-point damage,
  then change 23's blamed hit and change 22's armour lines with no attacker.
- The player's step (`player.rs`): upstream's root-motion override and change 25's ride
  hold, in one `StepHooks`.
- The script systems (`script.rs`): upstream put them in ordered steps (`ScriptStep`,
  #7899); change 24's patch sync stays in the input set.
- `read_for_load_packed` (`save.rs`): upstream's warning for a newer build's save, then
  change 1's remap for plugins that share a slot.
- GetLoadedTypeArray's plugin filter (`nvse_gaps.rs`): upstream made it one line; it keeps
  change 1's `form_is_of_mod_index`.
- GetOptionalPatch and SetOptionalPatch: change 24's answers over upstream's 0 for both.
  Upstream moved StopSoundAlt to `nvse_sound.rs`, so the copy here went.
- Tests and test lists: both sides' (`combat.rs`, `idles.rs`, `phys/tests.rs`,
  `residents.rs`).

Upstream had fixed two of these problems its own way, and its code was kept:

- Change 14 (`vats_highlight::put_copy`): #7847 reads only a mesh the main world keeps, and
  takes a copy's layout from the shape's own CPU mesh. Change 14's code went; its test
  stays and passes on upstream's fix.
- Changes 19 and 30 (`furniture::created_pose`): upstream's `placed_at` reads a reference
  the game made at run time from the simulation (`SimState`), for the arm-wrestling table's
  chairs. That is the played world change 30 read, so `created_pose` went. The created
  bed's two tests now ask `placed_at` and `drive_player`, and pass.
- The test fix in `codemod_projectiles` (see "Moved to the nightly"): upstream's test passes
  the argument now.

Upstream's new code was checked for what change 1 changed, a plugin's load position taken
as its FormID slot:

- kNVSE's folders by plugin and form (`nvse_anim_folders::form_folders`, #8075) built each
  form from the plugin's load position. They now go through the plugin's slot
  (`GameData::form_in_plugin`), as the JSON entries do.
- The test oracle upstream added for GetLoadedTypeArray's order (`udf_hot_path_tests.rs`)
  now sorts by the `u16` plugin position change 1 uses; it did not compile.
- The rest is no load position (`fnv-esm` `nvsd.rs` indexes a plugin's own masters) or
  only ever the official masters (a co-op guest's story plugins).

What else the merge needed to compile:

- Upstream's new tests build `By` without changes 22 and 23's fields. They give
  `not_actor: false` and `for_player: false` now (`combat.rs`, `vats_mode.rs`).
- Upstream made `PhysState::world` a `DeferredWorld` (#2081: the frame's last physics step
  on a thread of its own, off by default, every way into the world waiting for it). The
  tests of changes 25, 28 and 31 wrap their world in one (`.into()`).
- Upstream's combat view holds the physics world and asks for its queries at each use
  (`PhysView::physics`). Change 18's `bodies_at` asks `queries()`, hit volumes included,
  for its overlap.

## Moved to 0.10.0 at 35e88d78f (2026-12-18)

The base moved from `055c39e` to upstream `main` at `35e88d78f` (2026-12-18, 168 commits
later, still version 0.10.0), merged as before. Two files conflicted:

- `crates/fnv-script/data/encodings.json`: upstream added the animation group
  `DynamicIdle` (1) where change 7 added `DodgeForward` (11) and `TurnRight` (16). All
  three are kept. Upstream's name is the one B42 Melee Bash used that the compiler did not
  know (see "On 0.10.0, checked").
- `engine/nvf-play/src/script.rs`: upstream's `ScriptState::init_runtime`, with change
  24's patch options set right after it.

## The list, checked as a whole

On the nightly with changes 1 to 16, over the profile's 349 loadable plugins
(RideableCreatureFO3.esp needs Fallout3.esm and is left out) and its 545 active mod folders:

- `fnvtool ext report`: 2,025 of 2,025 units from source, none with their bytes kept
  (before change 13, the six FO4PowerArmor.esm scripts with `bool`s kept theirs). Functions
  still unknown, 34:
  - 26 bare words in Ezekiel Project's helmet-overlay quest script (see CODE-MODS.md, open
    items);
  - seven names in SD_RadiantInfinium.esp's `SDProcessAllActorsOld`, a function nothing
    calls, which reads variables its quest's script no longer has;
  - `GenericCheckForm` in HairPatcher.esp (2 calls). It sits beside xNVSE's documented
    GenericAddForm/GetForm/DeleteForm/ReplaceForm, and the mod tests it against -1, but no
    page or capture says what it does. Until one does, the statement is skipped, the mod
    finds every hair "already there", and changes nothing.
- `fnvtool ext script-runner --udf --run`: 82 Script Runner files and 72 user-defined
  function files, all compiled; the game restart, new game and exit files ran, none stopping
  (change 16).

## The whole fork, checked (2026-12-13 to 14, Linux)

With changes 1 to 33 in place, on nightly upstream `82dd533`:

- `cargo clippy --workspace --all-targets -- -D warnings`, at the root and in `engine/`:
  pass. The only warnings are upstream's vendored `gilrs`.
- `-p fnv-game`: integration tests 1,903 passed (1 ignored); library 845 passed (2 ignored).
- `-p fnv-script`: all tests pass, including the two new `nvsescript_runner` tests
  (change 16).
- `nvf-play`: `jip_physics::contact_tests` passes (change 15).
- `nvforever` library: `vats_highlight::` and `idles::` tests (change 14): 46 passed, including the new mesh test.
- After changes 17 to 19: `-p fnv-combat` 104 passed; `fnv-game` `synthetic` 192 passed
  (1 ignored), with the itr-NVSE check; `nvf-play` `combat::` and `jip_physics::` 140
  passed, with the new shot test; `nvforever` `furniture::` and `vats_highlight::` 18
  passed, and the created bed's test after; clippy at the root and in `engine/` again
  clean.
- After changes 20 and 21: `-p fnv-game` integration tests 1,904 passed (1 ignored), with
  the new B42 caster test; library 845 passed (2 ignored). `nvf-play` `combat::` 141
  passed, with the two new shot tests. Clippy at the root and in `engine/` clean again.
- After changes 22 and 23: `nvf-play` `combat::` 143 passed, with the two new script-shot
  tests; both fail with change 22 turned off. Clippy in `engine/` clean again. Nothing at
  the root changed.
- After change 24: `-p fnv-game` all 35 test binaries pass, 3,123 tests (4 ignored): the
  library 849 (2 ignored), with the four new `optional_patches` tests; integration tests
  1,904 (1 ignored). `nvf-play` `optional_patches::` 3 passed. Clippy at the root and in
  `engine/` clean again.
- After change 25: `-p fnv-game` all 35 test binaries pass, 3,125 tests (4 ignored);
  `-p fnv-ai` 381 passed; `nvforever` `actor_groups::` and `residents::` 51 passed;
  `nvf-play` `ride::` and `script_events::` 27 passed. Clippy at the root and in `engine/`
  clean again.
- After change 26: `-p fnv-game` all 35 test binaries pass, 3,127 tests (4 ignored);
  `nvforever` `nif_mirror::`, `actor_groups::` and `residents::` 145 passed; `nvf-play`
  `ride::` and `menu::model::` 91 passed. Clippy at the root and in `engine/` clean again.
- After change 27: `-p fnv-game` all 35 test binaries pass, 3,128 tests (4 ignored);
  `nvf-play` `ride::`, `script_events::`, `script::` and `menu::model::` 162 passed (4
  ignored). Clippy at the root and in `engine/` clean again.
- After changes 28 and 29: `-p fnv-game` all 35 test binaries pass, 3,129 tests (4
  ignored); `nvf-play` `phys::`, `player::`, `ride::`, `dropped::`, `script_events::` and
  `menu::model::` 263 passed (1 ignored), with the three new tests. Clippy at the root and
  in `engine/` clean again.
- After change 30: `nvforever` `furniture::` 11 passed, with the new system test.
  Clippy at the root and in `engine/` clean again. Nothing at the root changed.
- After change 31: `-p fnv-game` all 35 test binaries pass, 3,129 tests (4 ignored);
  `nvf-play` `falls::`, `phys::`, `player::`, `save::`, `ride::`, `dropped::`,
  `script_events::` and `menu::model::` 319 passed (4 ignored), with the three new tests
  and the one changed. Clippy at the root and in `engine/` clean again.
- After change 32: `-p fnv-ui` all 190 tests pass; `-p fnv-game` all 35 test binaries,
  3,129 tests (4 ignored); `nvf-play`'s whole library 4,034 passed (9 ignored), its 29
  `tool_kit::` tests failing at egui's debug-only texture assertion, outside this change.
  Clippy at the root and in `engine/` clean again.
- After change 33: `-p fnv-game` all 35 test binaries, 3,132 tests (4 ignored), with the
  three new tests and three of upstream's changed; `-p fnv-script` all 304 tests;
  `nvf-play` `save::`, `script::` and `script_input::` 117 passed (7 ignored). Clippy at
  the root and in `engine/` clean again.
- `fnvtool ext report` over the list's 349 plugins: 2,025 of 2,025 script units compiled
  from source, none kept as bytes. `fnvtool ext script-runner --run --udf` over the list's
  545 folders: 82 of 82 Script Runner files and 72 of 72 UDF files compile and run (78 of
  82 before change 16). [observed]
- The Linux and Windows dists were built from this tree with `tools/new-vegas-uncut/`.
- Not done: playing the list. Nothing above starts the game with the list's data. The B42
  Melee Bash report (see CODE-MODS.md) stays open until changes 20 to 23 are played,
  Fallout 4 Power Armor Features' uNPCPerks report until change 24 is. Changes 25 to 30
  were played on 2026-12-14 and 15, and change 31 on 2026-12-15. The portable bed works,
  and the giant cazador flies. Changes 32 and 33 are not yet played.

## On 0.10.0, checked (2026-12-17, Linux)

With changes 1 to 33 in place on upstream `main` `055c39e` (see "Moved to 0.10.0"):

- The root workspace, `cargo test --workspace --no-fail-fast` (debug): all 175 test
  binaries pass, 6,939 tests (27 ignored). Among them `fnv-game` 3,383 (5 ignored), with
  the new test for kNVSE's folders past the 255th plugin; `fnv-script` 338; `fnv-ui` 191.
- `nvf-play`'s library, `cargo test --release -p nvf-play --lib`: 4,732 passed (9
  ignored). `nvforever`'s, `cargo test --release -p nvforever --lib`: 5,287 passed (3
  ignored). Upstream's CI runs both in release. In debug, 48 tests stop at debug-only
  assertions, all in code this fork does not change: egui's (`tool_kit::` in `nvf-play`,
  29, as on 0.9.2; `preset_editor::panel::` in `nvforever`, 18) and Bevy's
  (`aerial::tests::the_fog_copies_follow_the_aerial_terms`, a schedule built inside
  `resource_scope`).
- Mutation check of the change 1 sibling: with the old shift switched back on at run
  time, `a_folder_for_a_plugin_past_the_255th_names_its_own_form` fails; with it off, all
  3 `anim_form_folders` tests pass. The file was put back byte for byte.
- `cargo clippy --workspace --all-targets -- -D warnings`, at the root and in `engine/`:
  clean, but for upstream's vendored `gilrs` (two warnings).
- Over the profile as it is today (400 plugins on, 772 mod folders: more than the 349 and
  545 above), `fnvtool` from the 0.10.0 and the 0.9.2 dists gives the same [observed]:
  - `ext report`: all 400 plugins load; 2,334 of 2,338 script units compile from source.
    Four keep their bytes, one each in plugins added since the check above: Charisma Plus
    (a syntax error), Agonize and HumanizeBrutalize (a name that is not a function), ICE
    (an unresolved name). Unknown function names, 9: SD Radiant Infinium's seven and
    HairPatcher's `GenericCheckForm`, as above, and Companion Command's
    `ClearModNVSEVars`. One unknown animation group name, B42 Melee Bash's `DynamicIdle`.
  - `ext script-runner --run --udf`: 209 of 209 Script Runner files compile, and the
    restart (160), new game (43) and exit (1) files run, none stopping; 139 of 139 UDF
    files compile.
- The Linux and Windows dists `NVU-F-0.10.0` were built from this tree with
  `tools/new-vegas-uncut/`.
- Not done: playing 0.10.0. Nothing above starts the game with the list's data.

## On 0.10.0 at 35e88d78f, checked (2026-12-18, Linux)

With changes 1 to 40 in place on upstream `main` `35e88d78f` (see "Moved to 0.10.0 at
35e88d78f"), in release, as upstream's CI runs the tests:

- The root workspace, `cargo test --workspace --release --no-fail-fast`: all 175 test
  binaries pass, 7,000 tests (28 ignored). Among them `fnv-game` 3,394 (5 ignored),
  `fnv-script` 340 and `fnv-ui` 196 (1 ignored).
- `nvforever`'s library: 5,370 passed (3 ignored). `nvf-play`'s library, with its test
  features: 4,787 passed (9 ignored).
- `cargo clippy --workspace --all-targets`, at the root and in `engine/`: clean, but for
  upstream's vendored `gilrs` (two warnings).
- Mutation checks for changes 35 to 40, each run as its own build with the file put back
  byte for byte afterwards (and touched, so the next build is not the mutant's):
  - 35, without the early record; 36, without the `GameMode` call, and with the old
    per-frame rule; 37, without the skip, and with the skip taken to every statement; 38,
    without the spelling; 39, without the VM's formatting, and without `Console` in
    `FORMAT_EX`; 40, each getter or setter without the calling reference, without the DNAM
    read, and without `PWAT` in `FIELD_SIGS`.
  - Each of the 13 makes its test fail. With the files put back, the tests pass.
- A first version of change 37 skipped every statement that called on an empty reference.
  Four of upstream's tests failed with it (two in `null_call_context`, one each in
  `string_settings` and `small_libs`): a bare call line and a `SetFunctionValue` line
  still stop the script. Change 37 now skips a `Let` only, and the four pass.
- Over the list's profile as it is today (400 plugins on, 769 active mod folders), with
  this tree's `fnvtool` [observed]:
  - `ext report`: all 400 plugins load; 2,336 of 2,338 script units compile from source.
    Two keep their bytes: Charisma Plus (a syntax error) and ICE (an unresolved name).
    Agonize and HumanizeBrutalize compile now (change 38). Unknown function names, 9: SD
    Radiant Infinium's seven, HairPatcher's `GenericCheckForm` and Companion Command's
    `ClearModNVSEVars`. No unknown enumeration name: upstream's `DynamicIdle` is B42 Melee
    Bash's.
  - `ext script-runner --run --udf`: 209 of 209 Script Runner files compile, and the
    restart (160), new game (43) and exit (1) files run, none stopping; 139 of 139 UDF
    files compile, none calling a function that nothing knows.
- The Linux and Windows dists `NVU-F-0.10.0` were built from this tree with
  `tools/new-vegas-uncut/`.
- Not done: playing. Nothing above starts the game with the list's data.
