# How the list's code reaches the engine

The words are the project's own (`docs/design/code-mods.md` §1.1):

- a **plugin** is an ESM or ESP;
- an **extender** is the xNVSE, JIP LN or JohnnyGuitar function library, which NVForever
  builds into the engine;
- a **code mod** is a package the engine loads into its sandbox (Lua scripts or a
  WebAssembly component, with a `codemod.toml`) and reaches only through the code mod API.

The architecture is the one in `docs/design/code-mods.md` §3: ESP scripts, the console and
the extenders reach code mods through the function registry (by name) and the event
dispatcher.

NVForever never loads an NVSE plugin `.dll` (`docs/design/code-mods.md` §1.2). So each
thing the list did through one takes one of three routes here:

| Route | When | Where it lives |
|---|---|---|
| 1. Nothing to add | The engine already has it: extender functions, Script Runner files, mods' menu XML | The player's own Data and mod folders |
| 2. Engine change | A script calls an extender function the engine lacks, or has as a stub | This fork's engine source, numbered in [LOCAL-CHANGES.md](LOCAL-CHANGES.md) |
| 3. Code mod | Behaviour the code mod API can express: script functions, events, the gameplay hooks, menus, bones | [`nvu-f/codemods/<id>/`](../../nvu-f/codemods/README.md) |

Which route a piece takes is decided from evidence: the engine's log (it names the
functions it does not have), `fnvtool ext report`, and what is seen in play.

## Where the frameworks stand in upstream today

From upstream's own notes at the base commit. None of this has been checked with this list.

| Framework | Upstream at `fed199e` | Source |
|---|---|---|
| xNVSE | Script functions, the extended script language and events are built into the engine | `README.md`, `docs/design/extender-compat.md` |
| JIP LN NVSE | Functions built in; its patches to the original game are not made again | `README.md`, `docs/design/extender-compat.md` §2 |
| JohnnyGuitar NVSE | Functions built in; several marked "Partly" | `README.md`, `docs/status.md` |
| Script Runner files (`Data\NVSE\plugins\scripts`) | Run with no plugin, at their prefix's moment: `gr_`, `gl_`, `ln_`, `gn_`. `gx_` files are not run | `docs/status.md`, `docs/spec-notes/ext-script-runner.md` |
| UIO (User Interface Organizer) | The engine's own menu reader takes mods' replaced, included and injected XML; UIO's extra operators are marked "Partly" | `docs/status.md`, `docs/spec-notes/uio-four-operators.md` |
| ShowOff, kNVSE and other smaller plugins | Several built since v0.6.0 | `docs/design/extender-compat.md` §2, `docs/status.md` |
| Code mod API | 0.1, with a Lua script host and a Rust SDK; `examples/codemods/grapple-swing` is a Lua code mod with a ledge mantle, on API 0.2 | `docs/codemods/README.md`, `examples/codemods/` |

## The list's pieces

The list's NVSE plugins are the 25 `.dll` files of the MO2 profile's active mod folders and
two more in the game's own `Data\NVSE\Plugins`, JohnnyGuitar and lStewieAl's Tweaks (the
others there are copies of the mod folders' ones, and `nvf_recorder.dll`, which no mod of
the list names, is left out here). New Vegas Drivables is off in the profile, and so is
the MO2 folder of JohnnyGuitar 5.15. "Answers" is what
`GetPluginVersion` / `IsPluginInstalled` give a script, from upstream's table
(`fnv_script::vm::jip::PLUGINS`, where 9999 is "installed, version never observed").

### Plugins whose script functions the engine builds

| Piece | Route | State on NVU-F | Change |
|---|---|---|---|
| JIP LN NVSE 57.30 | 1 | Built in; answers 57.30 (also as `JIP NVSE Plugin`). Its optional patches (`GetOptionalPatch`) answer for what NVForever does: `uNPCPerks` on, five patches by NVForever's own options, the rest off; `jip_nvse.ini` is not read | 2 to 5: units that kept their bytes; 24: optional patches |
| JohnnyGuitar NVSE (in the game's Data) | 1 | Built in; answers 528 | |
| ShowOff xNVSE | 1 | Built in; answers 184 | |
| kNVSE 37 | 1 | Built in, with animation folders and their conditions; answers 37 | |
| SUP NVSE | 1 | Built in; answers 9999 | |
| AnhNVSE 1.3 | 1 | Catalogue functions; answers 9999 | |
| Climate Control NVSE | 1 | Answers `ClimateControl` 9999 | |
| UIO | 1 | The engine reads `uio\public` itself; answers 9999 | |
| The Mod Configuration Menu (`MCM.dll`) | 1 | MCM's menus and ESP; `MCM Extensions` answers 1. Its ESP is 81st in the profile's order. Its slider window's Accept, Cancel and Default take the mouse (not yet played) | 32 |
| Improved Console 3 | 1 | The engine's console has its locals and result printing; answers 3 | |
| High Res Local Maps | 1 | The engine draws its own local map; answers 12 | |
| lStewieAl's Tweaks (in the game's Data) | 1 | Answers 975 | |
| Base Object Swapper | 1 | The engine reads `*_SWAP.ini` (`fnv-world/src/bos.rs`); the list ships none | |

### Plugins that patch the original engine

They have no script functions, and no script of the list asks whether they are installed
(the version checks the list's scripts make are below). NVForever has its own renderer,
memory and timing, so they have nothing to patch; what they changed in play is not made
again. Each could become a code mod (route 3) where the API can express it.

| Piece | What it changes in the original | State on NVU-F |
|---|---|---|
| NVAC (New Vegas Anti Crash), NVTF | The original's crashes and frame timing | Not needed |
| MLF (`mlf.dll`, Nexus 68714) | Not identified: its folder has no readme | Not made again; open |
| Shader Loader, Improved Lighting Shaders, Depth of Field Fix, Simple Fog Remover, MoonlightNVSE | The original renderer's shaders, fog and moonlight | Not made again |
| LOD Fixes and Improvements, LOD Flicker Fix | The original's distant land | Not made again |
| Viewmodel Shake Fix, Basic Console Autocomplete | First-person view shake, console completion | Not made again |
| yGTM (`yGTM.ini`: time multiplier, explosion push, spread settings, armed unarmed) | Game rules | Not made again; open |
| KCNVSE (`KC.dll`, its one setting turns dismemberment on) | Game rules | Not made again; open |

### Scripts and loose files

| Piece | Route | State on NVU-F | Change |
|---|---|---|---|
| Plugin scripts (400 plugins) | 1 | 2,336 of 2,338 extender units from source; Charisma Plus and ICE keep their bytes (LOCAL-CHANGES.md, "On 0.10.0 at 35e88d78f, checked"). On 349 plugins: 2,025 of 2,025, 34 functions unknown, none the list needs to start ("The list, checked as a whole") | 2 to 7, 13, 38 |
| Script Runner files and user-defined functions (the active mods' loose `NVSE` files) | 1 | 75 Script Runner files and 49 user-defined functions compile; restart, new game and exit ran | 5 |
| Climbing: the `Climbing` user-defined functions in the game's `Data\NVSE` (no plugin), ClimbingNV.esp (mod folder `Rappel`), ATE_LetMeClimbThat.esp | 1 | All compile; ClimbingNV's wall check `GetVATSFrontAreaFree` is answered; the no-plugin mod's lift is made and its contact check answered | 6, 9, 15 |
| Another Kick in the Head's dream conversation | 1 | `GetVATSFrontTargetVisible` is answered | 6 |
| Um Mounts III (`UmMountsIII.esp`) | 2 | Its scripts run headless: buying a mount, getting on, turning, getting off. The mount walks by the movement groups its script plays. The rider stays on it while it walks, kept at the mount's bone, on all four mounts (mole rat, bighorner, giant ant, giant cazador). Chet sells the mounts' deeds from the mod's sack in his store. The giant cazador flies: running lowers its gravity, holding B lifts it as it runs on, and its glide down lands as a fall at that gravity (played: it climbs as it runs and lands alive) | 25, 26, 27, 28, 31 |
| Illyism's rideable creatures ported to NV (`IllyismRideableCreaturesNV.esp`) | 2 | The same; the rider is carried from the mount's character. `RideableCreatureFO3.esp` needs Fallout3.esm and stays off | 25, 27 |
| NV Animated Portable Bed (`NVxAnimatedPortableBed.esp`) | 2 | Its item sets the bed down; the bed unfolds, Sleep uses it, and Pick up folds it and gives the item back (played, all three) | 10, 19, 29, 30 |
| Live Dismemberment (`LiveDismember.esp`) | 2 | Its hit handler reads the hit in progress, and its effect scripts' `GameMode` blocks run each frame. Not yet played | 35, 36 |
| Critical Damage Overhaul (`Critical Damage Overhaul.esp`) | 2 | The same, and its melee branches run: they come after a `Let` that reads the base form of the hit's projectile, which a melee hit has none of. Its projectile impact handler's script is empty, in the plugin itself (one log line). Not yet played | 35, 36, 37 |
| Legendary NPCs and Weapons (and its update plugin) | 2 | Its effect scripts' `GameMode` blocks run each frame. Not yet played | 36 |
| Agonize, HumanizeBrutalize | 2 | All their units compile from source: both write `Flee` for ForceFlee | 38 |
| Stealth Takedown Framework (loose `NVSE` files) | 2 | Its slow motion is set and undone: `Console` with a format string and a value | 39 |
| Bottle the Water (loose `NVSE` files) | 2 | An activator's or placeable water's water is found from the reference at the crosshair. Open water: not yet (the engine finds only activators' water) | 40 |
| Oven Cooker (loose `NVSE` files, with KEYWORDS) | 1 | Works headless: Z at an oven tagged by KEYWORDS gives the mod's repair message, and a repaired oven opens the campfire recipes. Animated Workbench is not in the list, so no idle plays | |
| Desert Ranger Interface | 2 | Its interface sheet and HUD pictures show: with them, the HUD, menus and minigames keep the game's look under Menu Font Sharp. Not yet played | 34 |
| Helmet Overlay 1.10 (`Helmet Overlay.esm`) | 1 | Its config is read from its mod folder under Mod Organizer 2, and the overlay it picks for each headwear lasts over the load. Its installer (a C# script) had not run; the files it places were copied in with the owner's leave. Not yet played | 33 |
| Vendor stock that mods place: Another Kick in the Head, Ammo Crafting Schematics, Cowboy Coffee, Classic Fallout Weapons Remastered, Dragonskin Tactical Outfit, Cyberware, AQS Sackful of Hats | 2 | Each puts a container its vendor owns in the vendor's cell (72 containers at 31 vanilla vendors, with Um Mounts III's); the vendors sell from them | 26 |
| NVU-F Core | 3 | Not yet checked; `build.sh` runs `fnvtool codemod check` on it | `nvuf-core` |

### Version checks in the list's scripts

[observed: the 343 plugins' source, 2026-12-11] The list's scripts compare `GetPluginVersion` /
`IsPluginInstalled` for JIP LN NVSE, `JIP NVSE Plugin`, JohnnyGuitarNVSE, `ShowOffNVSE
Plugin`, kNVSE, `UI Organizer Plugin`, `JIP PP LN` and Improved Console. Every threshold they
use passes with the answers above. One check cannot pass: Critical Damage Overhaul asks
for `ShowOffNVSE.dll` below 1.2, a name no plugin registers, so it gets -1 in the original
as here.

### Open, found with the list

- FPS Leaning's kNVSE animation overrides: each condition ends with a global variable
  followed by a number and no operator. The engine's compiler refuses it, so those overrides
  never apply. What the original makes of it is not known.
- NPCs Sprint kNVSE (TOTNW2 variant): its conditions name a form list that no plugin of the
  list has. A list matter: that variant is for a setup with its plugin.
- NV Animated Vending Machines Patch: its Script Runner file sets a global that no plugin of
  the list has; that line is skipped.
- HairPatcher.esp: `GenericCheckForm` (LOCAL-CHANGES.md, "The list, checked as a whole").
- Ezekiel Project's helmet overlays: the source of its overlay quest script
  (OpComOverlayQuestScpt) names 26 helmet folders as bare words that nothing declares; its
  compiled bytes do not match that source. The engine compiles the source, so those
  statements are skipped and those helmets may show no overlay.

Reported from play on 2026-12-12, and where each stands:

- Psyker 2.0's Psionic Research menu came up blank: fixed, LOCAL-CHANGES.md change 8.
- The Climbing mod (no plugin) never lifted the player: fixed, change 9.
- NV Animated Portable Bed: using its item from the Pip-Boy placed nothing. Fixed,
  change 10 (its item is an armour with no body slots, whose OnEquip places the bed).
- Workbench Repairs: the workbench showed its message box and then nothing. Fixed, change
  11 (the mod reads GetActionRef after the box closes; it now answers with the bench's last
  user).
- Ezekiel Project's kicks and takedowns did not knock NPCs back. Change 12 keeps a
  restrained victim in its takedown idle: the takedown gives up when that idle stops, before
  its knockdown. The kick's knockdown works headless (its keel-over spell knocks the target
  out after 2 s). Not yet seen in play.

Put back on 2026-12-12 with the list at 350 plugins, and checked:

- Fallout 4 Power Armor Features: 6 of its 29 scripts declare `bool`s, which the compiler
  refused, so they ran none of their extender calls. Fixed, change 13.
- B42 Melee Bash and Pipboy Holo Panel ESPless (with its INI): compiled in full by the
  list-wide check (LOCAL-CHANGES.md, "The list, checked as a whole").

Reported from play on 2026-12-13 (all 349 plugins loading), and where each stands:

- The Climbing mod loaded but holding space against a wall did not lift the player or play
  its animation: it asks for the player's contacts first, and the player had none. Fixed,
  change 15.
- Workbench Repairs: the prompt showed and then nothing. The build played was made before
  change 11; the next build has it.
- VATS: marking a target and firing crashed. Fixed, change 14.
- Fallout 4 Power Armor Features: its MCM menu (through MCM Extender) was blank. Its four
  Script Runner files, which build the menu's pages, did not compile. Fixed, change 16.
- B42 Melee Bash: no stagger and no damage. Headless, every step before the swing passes
  (the version checks, the quest, the bash key X, the gun-only weapon check: a melee weapon
  does nothing, by design). A later play log showed the rest: the invisible caster stands
  at the player's head and each attack ray struck the player at its start (0 damage, the
  player's hit flash). Fix in change 18, not yet played.

Reported from play later on 2026-12-13, on the build with changes 14 to 16:

- Fallout 4 Power Armor Features: its Script Runner files now run, and its start-up check
  showed "install itr-NVSE 1.1.0". Fixed, change 17.
- B42 Melee Bash: the player took the hit indicator, the target nothing. Change 18.
- NV Animated Portable Bed, set down from the inventory: "Sleep" did nothing. Change 19
  looked in the wrong world; fixed in change 30 (found on 2026-12-14). "Pick up" worked on
  the bed the plugin places; on a bed set down it did nothing (found on 2026-12-14, change
  29). [observed] The same log shows two beds set down from two clicks on the inventory row
  half a second apart; whether two were carried is not known.
- Barter menus small and blank. Not fixed. The menu comes from Vanilla UI Plus
  (`menus\barter_menu.xml`), whose list height is the HUD's `_VUI+ContainerHeight` (420)
  divided into whole rows of the measured font 2 height. Headless (no fonts), the rows
  measure 0 and the lists 0 high; in the game the global font samples are measured, so the
  cause there is unknown. Workaround: list the tile menus in `NVForever.ini` without
  BarterMenu, which draws the engine's own barter menu. Next step: a screenshot of the menu.

Reported from play later on 2026-12-13, on the build with changes 17 to 19. The owner
reports that only the bash still fails:

- B42 Melee Bash "just damages the player now". [observed] The play log (14:08–14:09) shows
  four bashes. B42 puts its caster at the start of a bash and fires one ray a frame for
  five frames from there:
  - first person: at the eye;
  - third person: on the player's own x and y, 90 units up.

  In the fourth bash, two rays struck the player's head for 0 damage, and the player died
  at once. The caster was not drawn, so every ray had left its centre level. The rays left
  from inside or behind a player who had moved on, so change 18 did not pass them, and the
  script's pitch and fan did nothing. Fixed in changes 20 (the caster stands in for the
  player, and its shots pass the player) and 21 (the shots leave and aim along the
  caster's ProjectileNode as the script sets it). Not yet played.
- Critical Damage Overhaul then killed the player. [observed] Its own hit handling runs on
  every hit, a 0-damage one too, and the player died at once ("the player died (no hit: an
  effect's drain or a script)"). [hypothesis] From its decompiled script: it works out its
  own damage for the hit and kills the target when that is above the target's health. B42
  gives the player 999% EMP resistance and its own hit handling skips the player, so in the
  original its rays do not reach the player. With change 20 they do not reach the player
  here either, and CDO has no hit to act on.

Reported from play on 2026-12-13 (18:37), on the build with changes 20 and 21:

- B42 Melee Bash now damages the NPC, but there is no stagger, and a friendly NPC does not
  turn hostile. [observed] The play log shows five rays striking Easy Pete for 1 or 2
  each. He "is attacked by B42BashAttackerREF ... and fights back": he took the hidden
  caster for his attacker. The stagger is B42's own: its OnHit handler plays a hit-reaction
  idle, but only for a hit with no valid attacker. With the caster as the attacker, it took
  every hit for a door or a container struck. Fixed in changes 22 (the shot of a reference
  that is not an actor hits with no attacker) and 23 (when that reference stands in for the
  player, the struck actor holds the hit against the player: a neutral NPC, or a friend out
  of combat, turns hostile and the assault is a crime; an ally lets the usual friendly hits
  pass first). Not yet played.

Reported from play on 2026-12-13 (20:33), on the build with changes 22 and 23:

- Fallout 4 Power Armor Features showed, at start-up and at each load, a message box asking
  for JIP LN NVSE's uNPCPerks option, though the owner's `jip_nvse.ini` sets `uNPCPerks=2`.
  [observed] Both of its set-up functions (game restart and load) ask `GetOptionalPatch`
  about uNPCPerks first and stop below 1. The engine answered 0 for every patch, and it
  reads no extender's INI (upstream's ruling, `docs/design/extender-compat.md` §8.4). So
  the rest of FO4PA's set-up never ran. Fixed in change 24: NVForever's actors already hold
  the perks scripts give them, so `uNPCPerks` answers 1, and the patches NVForever has as
  its own options answer those options' settings. uNPCPerks's second mode (random perks for
  human NPCs) is not built. Headless, both set-up functions now run past the check
  [observed]. Not yet played.

Asked on 2026-12-13: make the riding mods work (Um Mounts III and Illyism's rideable
creatures).

- Headless, both mods' scripts run through, and neither calls a function the engine lacks
  [observed]. The engine did not do what they ask:
  - a movement group a script played (`Forward`, `FastForward` …) played in place, so the
    mounts never moved;
  - Um Mounts III asks `Idle` and then `Forward` every frame, and `Forward` waited behind
    the `Idle`;
  - turning a mount set its AI afresh every frame;
  - the rider fell, was pushed off the mount, and getting on or off (a move of more than
    32 units) went behind a loading screen.
- Fixed in change 25: movement groups walk their actor at the clip's pace, an actor's last
  group of a frame counts, a walking actor's SetAngle turns its walk, and a rider a script
  keeps on a mount is carried by it, getting on and off at once.

Reported from play on 2026-12-14, with change 25:

- Getting on Um Mounts III's giant cazador put the player high in the sky, behind a loading
  screen, and dropped them. The world place of an NPC's or a creature's node counted the
  actor's place twice. The mod keeps its rider at the cazador's tail bone, which need not be
  over the mount's block that change 25's ride test asks for. Fixed in change 26: the
  actor's place counts once, and a rider kept at a living actor's node rides it.
- Chet did not sell the mounts' deeds. The mod puts them in a sack Chet owns in his store,
  with nothing else that links it to him, and the engine did not sell from such a container.
  Fixed in change 26. That also stocks the vendors of seven more mods (table above).
- Still open: SetActorGravityMult is kept but does not change an actor's fall. Um Mounts
  III's cazador flight (its run mode) is not yet checked.
- Played with change 26 on 2026-12-14 (below).

Reported from play on 2026-12-14, with change 26:

- Chet sold the mounts' deeds: his barter sold from the mod's sack, and the cazador was
  bought [observed].
- Getting on the giant cazador held the player on it, but each move forward hit a loading
  screen. The mole rat did the same. The owner asked for all the mounts to work.
- The engine asked which actor SynchronizePosition kept the player on after the scripts'
  frame. By then the game holds a stand-in world, without the references scripts made, and
  every Um Mounts III mount is one (bought). So the rider rode only by change 25's block
  test. That test failed at the mount's first step, the move was taken for a dismount, and
  the next move was a travel. Fixed in change 27, for all four mounts: the game decides
  this in its tick. The rider is now also carried from the mount's character (Illyism's
  mounts too).
- Still open: SetActorGravityMult is kept but does not change an actor's fall, so the
  cazador's flight (its run mode, then B) is not built.
- Played with change 27 on 2026-12-14 (below).

Reported from play on 2026-12-14 (20:32), with change 27:

- The mounts ride: getting on, walking, running, turning and getting off, with no loading
  screen [observed]. The owner: "giant cazador and mounts work now".
- The giant cazador did not fly, and pressing B made it "freak out". [observed] Each frame
  that B was held while it ran, its script raised it 2 units with SetPos. The engine took
  each one for a move to a new place: it started the cazador's AI again from there and took
  its character away, up to 57 frames in a row, so the cazador stood shaking where it was.
  Its gravity multiplier (0.2 while it runs) changed nothing. Fixed in change 28: a SetPos
  that moves a walking actor a step moves its character and its walk goes on, and
  SetActorGravityMult now changes how an actor falls. Played with change 28 (below).
- NV Animated Portable Bed, set down from the inventory, did not open up. It showed Sleep or
  Pick up, and Pick up did nothing. [observed: the play log of 2026-12-14 00:37] The engine
  drew the bed set down, but not as something the scripts' groups play on. So its unfold
  and its fold never played, and its Pick up waits while the fold plays. Fixed in change 29:
  a created reference's own groups play, as a placed one's do. Its Sleep was thought fixed
  in change 19; it was not (below). Played with change 29 (below).

Reported from play on 2026-12-14 (22:29 and 23:08), with changes 28 and 29:

- The giant cazador flies. The owner: "flew cazador, that worked. little wonky still".
  [observed: the play log of 22:29] Every climb the script made was a step, and none
  started its AI again. What looked wonky is not yet known. Two things the log shows:
  - its walk and run clips took turns as the climbs began and ended;
  - in a fight with bloatflies at the end, it turned alert and calm again 16 times in 4
    seconds, drawing and putting away, until they killed it.
- The Portable Bed set down unfolds, and Pick up gives it back [observed: the play log of
  23:08]. The owner: "Bed now unfolds correctly and gets put back in inventory upon
  selecting pickup".
- Its Sleep still did nothing: nine tries, each "no such reference". Change 19 looked the
  bed up in the stand-in world that the script runtime holds outside the scripts' frame,
  which has no references that scripts made. Fixed in change 30: it is looked up in the
  played world. Played on 2026-12-15 (below).

Reported from play on 2026-12-15 (19:02), with change 30:

- NV Animated Portable Bed: Sleep on a bed set down works. The owner: "I confirmed the
  portable bed is working now."
- Um Mounts III's giant cazador. The owner: in the original it "flew diagonal upwards when
  pressing shift + b, it would take off in an upwards arc", and "gradually descended". Here
  it went "very jankily ... upwards one Z axis at a time and then go down from flight
  wayyyyy too fast", and "rapidly descended to the point of killing the cazador".
  [observed: the play logs of 2026-12-14 22:29 and 2026-12-15 19:02]
  - Each step of a climb put its character where the script put the cazador. That place
    lags its character by up to a frame, so each step took back the frame's run: the same
    x and y over a 4-second climb.
  - A landing killed it: `lands from 2362 units: 5720.2 fall damage`. The fall was counted
    from the highest point of its flight, over climbs and glides. Its last climb had ended
    1.6 seconds before, about 300 units above where it landed.

  Fixed in change 31, played on 2026-12-15 (21:07): "the cazador works now".
  - a script's step moves the character by the step, so the cazador climbs as it runs;
  - a step measures its fall from there;
  - a fall counts at the gravity it was fallen at, so its glide at 0.2 lands as a fall of
    a fifth of its height.
- Open: the cazador's health. Under bloatfly fire it loses far more than the hits the log
  shows, 0.7 each. At 19:02 the HUD read 97 % (775 of 800) 7 seconds before the first
  bloatfly opened fire, and the first hit, 2.4 seconds after, left 29. At 22:29 (back from
  an autosave) the first hit left 58, and between the next two it fell from 54 to 3. At
  21:07 the HUD read 7 % before any hit, and a hit of 1.7 took it from 51 to 26. After the
  first hit its maximum reads 59, where its record says 800. Not looked into yet.

Reported from play on 2026-12-15 (21:07), with change 31:

- Um Mounts III's giant cazador flies: "the cazador works now" (above, and change 31).
- Fallout 4 Power Armor Features in MCM: its sliders (for example the super jump's
  percentages) "function but don't allow you to press accept to accept numerical changes".
  [observed: the play log] The meter's arrows took the clicks; every other click in the
  slider window landed on the window's background. MCM's Accept, Cancel and Default are
  hotrects with a click sound and no `target`, and NVForever's pointer took only targets.
  Fixed in change 32, not yet played: a hotrect with no `target` that asks for the pointer
  (a click or mouse-over sound, `draggable`) takes it.

Asked on 2026-12-16: make Helmet Overlay work.

- [observed: the play log of 23:24] The T-45d Power Helmet was put on three times, and no
  overlay showed. UIO had added the mod's HUD tiles.
- Three causes, two fixed in change 33 (not yet played):
  - Its installer, a C# script, had not run under Mod Organizer 2, so its config and
    overlays were not where its scripts look. The owner allowed copying them in; nothing
    in the mod folder was moved or deleted.
  - Its config is read as `data\Helmet Overlay\...`, a path under the game's folder, and
    NVForever looked for those only on disk, not in Mod Organizer 2's mod folders.
  - The overlay it picks for each headwear is kept in temporary variables, set once at
    the main menu, and NVForever dropped those at the load.

Asked on 2026-12-17 and 18: make Desert Ranger Interface, Live Dismemberment and the
list's other animation, kNVSE and loose-file (ESP-less) mods work on 0.10.0.

- Desert Ranger Interface no longer showed on 0.10.0. Upstream's Sharp now draws the HUD,
  menus and minigames with vector lines in place of the game's pictures, and the row was
  set to Sharp. Fixed in change 34: a mod's copy of those pictures keeps the game's look.
- [observed: the owner's play logs of 2026-12-17 and 18, and the plugins' scripts]
  Critical Damage Overhaul and Live Dismemberment read the base game's hit getters in
  their hit handlers and got the previous hit (change 35); their effect scripts, and
  Legendary NPCs', keep their per-frame work in `GameMode` blocks, which never ran (change
  36); Critical Damage Overhaul stopped on calls on an empty reference, tens of thousands
  of times, skipping its melee branches (change 37).
- Agonize and HumanizeBrutalize ran from their compiled bytes over one word (change 38).
- [observed: the compile warnings over the list's 262 loose Script Runner and UDF files]
  Stealth Takedown Framework's slow motion lost its value (change 39). The other
  dropped values are calls whose signatures upstream keeps at three parameters until the
  original game's are captured (`IsAnimPlayingEx`, `SetJohnnyOnRenderUpdateEventHandler`,
  `PushActorNoRagdoll`), `SetCombatDisabled`'s second, and Dialogue Emotion Manager's
  `SetDialogResponseOverrideValues`, which is a stub.
- Oven Cooker works headless (table above). Bottle the Water never found water: the
  reference at the crosshair was asked with no argument (change 40). A sweep of all 200
  catalogue functions that take a calling reference and an optional form found no others
  that ignored it.
- Still open: ICE's hit handler (its script keeps its bytes, and the handler is refused as
  not a function script), Charisma Plus (a syntax error), Bottle the Water at open water.
