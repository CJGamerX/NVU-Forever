# NVUW-Forever: Uncut Wastelands Forever

This is a fork of [LootJunkieAzza/NVForever](https://github.com/LootJunkieAzza/NVForever), based on its `main` at `35e88d78f` (2026-12-18, version 0.10.0; branch `new-vegas-uncut-nightly`). It adds 40 engine changes so that the code mods of a 400-plugin Mod Organizer 2 mod list run. Each change fixes something a real mod in that list hit, found either headless or in play. The changes are offered upstream in [draft PR #8182](https://github.com/LootJunkieAzza/NVForever/pull/8182).

Until 2026-12-18 the fork was called NVU-F (New Vegas Uncut Forever). The build scripts, the dist folders (`NVU-F-<version>-…`), `nvu-f/` and the `NVU-F local change N` tags in the code keep that name.

Every change is written up in [docs/new-vegas-uncut/LOCAL-CHANGES.md](docs/new-vegas-uncut/LOCAL-CHANGES.md): what it does, why, the evidence (tagged [documented], [observed], [hypothesis] or [design]), how it was checked, and the mutation checks. [docs/new-vegas-uncut/CODE-MODS.md](docs/new-vegas-uncut/CODE-MODS.md) lists which mod each change serves and what still doesn't work. In the code, each change is marked with an `NVU-F local change N` comment.

## Building

- Linux: `bash tools/new-vegas-uncut/build.sh --src .` builds into `dist/NVU-F-<version>-x86_64-linux/`.
- Windows, cross-compiled from Linux with the GNU toolchain: `bash tools/new-vegas-uncut/build-windows.sh --src . --gnu` builds into `dist/NVU-F-<version>-x86_64-windows/` and a zip next to it.
- `nvu-f/` holds the mod list's profile (no mod files) and one small Lua code mod. [NEW-VEGAS-UNCUT.md](NEW-VEGAS-UNCUT.md) is the status page.

As with NVForever, you need your own copy of the game. Nothing here ships Bethesda content.

## What the build does

The Linux build script:
1. It checks for the tools it needs.
2. It compiles `fnvtool`, the launcher, the game (`nvforever`) and the asset viewer in release mode.
3. It checks NVU-F's code mod with `fnvtool codemod check`.
4. It puts everything in one folder: the four programs, `schemas/`, `lang/`, the docs and `codemods/nvuf-core`.

The Windows script does the same, cross-compiled, but leaves the code mod check to the Linux build. It also strips debug info from the programs and zips the folder.

The result is NVForever with the 40 changes, for one job: running the New Vegas Uncut mod list.
- It plays Fallout: New Vegas from your own game folder. It only reads `Data` and never writes into the game folder or `Documents\My Games\FalloutNV`.
- Started on the list's Mod Organizer 2 instance (`--mo2`, see [docs/mod-organizer-2.md](docs/mod-organizer-2.md)), it loads all 400 plugins of the list in its order; upstream stops at 255.
- It compiles 2,336 of the list's 2,338 script units that use the script extenders from their source. Then it runs them, with the fixes below: the mounts of Um Mounts III and Illyism's rideable creatures, the giant cazador's flight, the NV Animated Portable Bed, climbing, B42 Melee Bash, the FO4 Power Armor Features menu, Live Dismemberment and Critical Damage Overhaul's hit and effect scripts, Desert Ranger Interface, Bottle the Water, Stealth Takedown Framework's slow motion, and the other mods named in the changes.
- `nvuf-core` is a small Lua code mod that shows NVU-F's code mods run. After a game loads, the log says `NVU-F code mods running (build 1)`, and `NVUF_Build` in the console answers 1.

To play, unpack the Windows zip, or use the Linux folder, outside the game folder, and start `nvforever-launcher`. The first time, point it at your Fallout: New Vegas folder. What has and hasn't been played yet is under [Checks](#checks) and [Still open](#still-open).

## The changes, by area

### Load order
- **1. More than 255 plugins.** The load order keeps up to 4,096 plugins, where upstream drops everything past the 255th along with its dependents. With 255 or fewer, nothing changes. Past that, the tail plugins share slot 0xFD, and each tail plugin's new records get FormIDs there in load order. On 0.10.0 this also covers kNVSE's new animation folders by plugin and form (#8075).

### Script compiler and runtime (`fnv-script`)
- **2.** A comma right after a function's name on a `set` line is read as the argument separator (Universal Item Sorter).
- **3.** A `TestExpr` line may declare variables without parentheses (SD Radiant Infinium).
- **4.** A record renamed after its script was compiled: unresolved names are matched to the unit's unclaimed SCRO forms in order of use. That second pass is kept only if it has fewer errors (Dead Money Tweaks).
- **5.** A `set` of a variable the target's script no longer has is left out with a warning, instead of failing the whole unit (Another Kick in the Head, Claim the Mojave).
- **7.** Missing enumeration names are added (`DodgeForward`, `TurnRight`, the `Door` form type), and variables are accepted where an actor value is expected (six plugins, including both riding mods).
- **13.** `bool` variables in NVSEScript, compiled as `int` (Fallout 4 Power Armor Features: all 29 of its scripts are in that language).
- **16.** Script Runner files and CompileScript text written in NVSEScript are translated first, as the console already did (FO4 Power Armor Features' MCM page was blank).
- **37.** A `Let` that calls a function on an empty reference is skipped, and the script goes on, as other errors in a `Let` are; any other statement still stops (Critical Damage Overhaul's melee branches never ran).
- **38.** `Flee` is read as ForceFlee, as the GECK read it (Agonize and HumanizeBrutalize ran from their compiled bytes, where extender expressions can't be read).
- **39.** `Console "format" values` runs the line the format string makes with the values; they were dropped (Stealth Takedown Framework's slow motion).

### Script functions and plugin answers (`fnv-game`)
- **6.** VATS area queries for Back and Front, and the four `GetVATS…TargetVisible`, callable from scripts. Before, they read 0 (the Climbing mod's wall test, AKH).
- **11.** Outside OnActivate, `GetActionRef` and `IsActionRef` give the reference's last activator (Workbench Repairs).
- **17.** `IsPluginInstalled "itr-nvse"` answers 1 (version 1.1.0); the engine already runs its functions (FO4 Power Armor Features' start-up check).
- **24.** `GetOptionalPatch` answers whether NVForever already behaves as that JIP LN patch would, e.g. `uNPCPerks` gives 1, since any actor holds the perks scripts give it. Before, every name gave 0 (FO4 Power Armor Features asked at every load).
- **33.** A script's file path under the game's folder that starts with `Data\` now reads the Data the game sees, Mod Organizer 2's mod folders included (`ReadArrayFromFile`, `ReadStringFromFile` and the other file readers). JIP's temporary (`*`) variables now last over a load, as the event handlers do. Helmet Overlay needs both: it reads its config that way, and keeps each helmet's overlay in such variables, set once at the main menu. Before, no overlay showed.
- **35.** In a hit handler, the base game's `GetHitLocation` and `GetLastHitCritical` read the hit being handled, as JIP's getters do. Before, they read the previous hit (Live Dismemberment, Critical Damage Overhaul).
- **36.** An effect script's `GameMode` block runs each frame of the effect, after its `ScriptEffectUpdate` (Critical Damage Overhaul, Live Dismemberment and Legendary NPCs keep their per-frame work there).
- **40.** A calling reference stands for the activator, placeable water or base container a function otherwise takes: `rRef.GetActivatorWaterType` and the sound getters, `SetActivatorWaterType`, `BaseAddItem` and `BaseRemoveItem`. A placeable water's water is read too (Bottle the Water found no water). A sweep of all 200 catalogue functions of that shape found no other.

### Player movement, furniture, inventory, menus (`nvf-play`, `nvforever`)
- **8.** A recipe menu a script opens while the Pip-Boy inventory is up replaces the inventory, instead of opening blank (Psyker's Psionic Research).
- **9.** A script's small move of the player (SetPos Z a few units a frame) is made at once, not dropped as "already there" (the Climbing mod, jetpacks, ledge grabs).
- **10.** Armour with no body slots still runs its OnEquip from the inventory (NV Animated Portable Bed's item).
- **15.** The player's contacts (`GetContactRefs`) are what a slightly larger capsule touches: floor, wall, a person beside them. Before, the list was always empty (the Climbing mod).
- **19.** The player can use furniture a script created with PlaceAtMe (the Portable Bed's Sleep button). Since 0.10.0 upstream's own `furniture::placed_at` does this.
- **29.** A reference a script creates (PlaceAtMe) plays its own animation groups, as a placed one does. The Portable Bed set down from the inventory now unfolds, and its Pick up, which waits while the bed folds, gives the item back.
- **30.** Change 19 looked the bed up in the stand-in world that the script runtime holds outside the scripts' frame, which has no script-made references, so Sleep on a bed set down still did nothing. The bed is now looked up in the played world. Since 0.10.0 upstream's `placed_at` does this too, and its code is used.

### Menus and the pointer (`fnv-ui`, `nvf-play`)
- **34.** Under Menu Font Sharp, 0.10.0 draws the HUD, menus and minigames with vector lines in place of the game's pictures. When a mod gives those pictures (Desert Ranger Interface's interface sheet), those screens keep the game's pictures and font. The main and pause menus and Quick Loot still follow the row.
- **32.** A button made as a `<hotrect>` with no `target` of its own takes the mouse when it asks for it, with a click sound, a mouse-over sound or `draggable`. MCM's slider window has three such buttons, Accept, Cancel and Default, so a slider's new value could not be accepted with the mouse (Fallout 4 Power Armor Features' settings, among others).

### AI and VATS rendering (`nvforever`)
- **12.** A restrained NPC (SetRestrained 1) no longer breaks out of a script's idle for combat or to walk (Ezekiel Project takedowns).
- **14.** VATS's target outline no longer panics on a mesh whose data has moved to the render world. Marking a target and firing crashed the game. Upstream fixed the same crash (#7847); since 0.10.0 its fix is used, and this change's test checks it.

### Scripted shots and blame (`fnv-combat`, `nvf-play`): B42 Melee Bash
B42 fires a fan of short "rays" with FireWeapon from a hidden marker at the player's head, and staggers its target from its own OnHit handler. Each of these changes fixed the next failure in that chain:
- **18.** A scripted shot passes through the bodies its starting point is inside (the rays had hit the player).
- **20.** A reference moved to the player's eye or into the player's body stands in for the player, and the player's shots pass it.
- **21.** FireWeapon from a reference that isn't drawn still uses its model's ProjectileNode, so the script's aim settings work.
- **22.** A shot from a non-actor (marker, activator) hits with no attacker, unless a script named one, so B42's OnHit handler sees it.
- **23.** A hit by a reference standing in for the player counts as the player's: a friendly NPC that gets bashed turns hostile.

### Riding: Um Mounts III and Illyism's Rideable Creatures NV
- **25.** Movement animation groups (`PlayGroup Forward`, `Backward`, `Left`, `Right` and the Fast versions) walk the actor by root motion instead of playing in place. A rider a script holds on a mount stays on it and is carried with it, instead of each move being a travel.
- **26.** An NPC's or creature's node is placed in the world counting its position once, which fixes `SynchronizePosition` to an actor's node. A player kept at a living actor's node is treated as riding it. A vendor sells from a stash another plugin gave it (Chet selling the mount deeds).
- **27.** The game decides "the player rides this actor" in its own tick, because the engine asks later, when only a stand-in world without script-made references is in place. Every bought mount is such a reference, so each step forward had become a dismount followed by a travel behind a loading screen. The rider is now also carried from the mount's physics character. This covers all four Um Mounts mounts (mole rat, bighorner, giant ant, giant cazador), and the carry fix covers Illyism's too.
- **28.** A script's SetPos that moves a walking mount a step (64 units or less) moves its physics character, and its walk goes on. Before, each one restarted the mount's AI, so a giant cazador held at B shook in place. `SetActorGravityMult` now changes how an actor falls. Together they let the giant cazador fly: running sets its gravity to 0.2, and holding B lifts it 2 units a frame.
- **31.** That step now moves the mount's character *by* the step. Before, it moved it to where the script put the mount, which lags up to a frame behind, so each step took back the frame's run and the cazador rose straight up in jerks; now it climbs as it runs. A step also restarts the mount's fall, and a fall counts at the gravity it was fallen at: the cazador's glide at 0.2 lands as a fall of a fifth of its height. Before, a landing was counted from the top of the whole flight and killed it.

## Checks

On 0.10.0 (upstream `main` `35e88d78f` merged in), 2026-12-18, on Linux, in release as upstream's CI runs the tests:
- Root workspace: all 175 test binaries pass, 7,000 tests (28 ignored), among them `fnv-game` 3,394, `fnv-script` 340 and `fnv-ui` 196.
- `nvf-play`'s library, 4,787 tests, and `nvforever`'s, 5,370, pass.
- Clippy is clean at the root and in `engine/`, apart from the vendored `gilrs`'s two deprecation warnings.
- Over the list's profile as it is today (400 plugins, 769 active mod folders), `fnvtool`: all 400 plugins load, 2,336 of 2,338 script units compile from source (Charisma Plus and ICE keep their bytes), all 209 Script Runner files compile and the 204 that run at a restart, a new game or the exit run, and all 139 UDF files compile.
- Mutation checks: with each new fix taken out, its test fails (11 checks for change 34, 13 for changes 35 to 40). Change 29 has no test of its own; see LOCAL-CHANGES.md.
- Played on Windows under Proton: changes 1 to 31, on 0.9.2. Changes 32 to 40, and the 0.10.0 build, haven't been played yet. Not every change has been put to its test in play: B42 Melee Bash (20–23) and Fallout 4 Power Armor Features' uNPCPerks (24) are still open, see CODE-MODS.md. The Portable Bed works: it unfolds, Sleep works, and Pick up gives it back. The giant cazador flies: it climbs as it runs, glides down and lands alive (change 31).

## Clean-room
No xNVSE, JIP LN or JohnnyGuitar source was used, and no game executable was read. Mod behaviour comes from `fnvtool` decompiles of the plugins and from NVForever's own play logs.

## Still open
- Not yet played: changes 32 to 40 and the 0.10.0 build as a whole (1,434 upstream commits merged in).
- Two script units keep their compiled bytes instead of running from source: Charisma Plus (a syntax error) and ICE (an unresolved name); ICE's hit handler is refused as "not a function script". Companion Command calls `ClearModNVSEVars`, which NVForever doesn't know yet. B42 Melee Bash's `DynamicIdle` is known since upstream `35e88d78f`, and Agonize and HumanizeBrutalize run from source since change 38.
- Bottle the Water at open water: the engine finds only an activator's water.
- The giant cazador loses far more health than the hits the log shows, and after the first hit its maximum reads 59 where its record says 800.
- The rest of what is open is in [CODE-MODS.md](docs/new-vegas-uncut/CODE-MODS.md).

---

*The upstream NVForever README follows.*

# NVForever

An open-source, clean-room reimplementation of the **Fallout: New Vegas** engine, in the
spirit of OpenMW. It runs on the data files of *your own copy* of the game; it ships no
Bethesda content and contains no Bethesda or Gamebryo code.

NVForever is not affiliated with or endorsed by Bethesda Softworks, ZeniMax Media,
Microsoft or Obsidian Entertainment. See [LEGAL.md](LEGAL.md).

## Getting started

1. Own and install *Fallout: New Vegas* (base game; DLC optional).
2. Download a build from the [releases page](https://github.com/LootJunkieAzza/NVForever/releases)
   and unpack it **outside** the game folder.
3. Run `nvforever.exe` (or `./nvforever.sh` on Linux) and point it at your game folder
   when asked.

The Windows programs are not code-signed yet, so the first start may bring up SmartScreen's
**Windows protected your PC** with an unknown publisher. That is about the missing
signature, not a detection. Download only from the releases page above and, if you want to
be sure, compare the archive's checksum with `SHA256SUMS.txt` on the same release
(`Get-FileHash` in PowerShell). If they match, open the prompt's details and choose to run
the program.

NVForever never writes into the game folder. Its settings, saves and logs live in
`Documents\My Games\NVForever`. To keep them elsewhere (another drive, or out of a
OneDrive-synced Documents), use **Home folder → Change…** on the launcher's Game folder
page: it copies your settings, load order, saves and mods to the new folder (or starts
empty there) and leaves the old folder as it was.

Optional: NVIDIA DLSS upscaling on an RTX graphics card (Windows), with files downloaded
from NVIDIA: see [docs/dlss.md](docs/dlss.md).

Optional: the launcher's look, from its built-in themes to your own colours: see
[docs/launcher-themes.md](docs/launcher-themes.md).

## Mods

- **Mod Organizer 2:** add `nvforever.exe` to MO2's executables (the drop-down beside
  **Run**, then **<Edit…>**) and start it from there. It loads the plugins ticked in MO2,
  in MO2's order, and the game folder MO2 manages. See
  [docs/mod-organizer-2.md](docs/mod-organizer-2.md). `--mo2` only reads that instance.
  Started from MO2, NVForever leaves out the launcher's own mods folder.
- **Without a mod manager:** put the mod in the game's `Data` folder, then turn its plugin
  on in `Documents\My Games\NVForever\plugins.txt` with a `*` in front of its line. The
  order of the lines is the load order. NVForever keeps its own list, so the original
  game's mod list is not changed. A plugin, archive, or loose file in `Data` is still read.

The launcher's Mods page is its own manager. Mod folders live in the launcher
home's `mods` folder, not in the game folder: `Documents\My Games\NVForever\mods`
on Windows, `~/.local/share/nvforever/mods` on Linux, or under `NVFOREVER_HOME`
when it is set.

- Drop a folder or an archive on the mod list. An installer that needs a choice
  opens its own window. New plugins from that folder appear in the list.
- Drag a folder to move it. The bottom checked folder wins when two share a file.
  **Conflicts** marks a shared file green when this folder's copy is used, and red
  when a lower folder's copy wins (**Hide conflicts** turns the marks off).
- Drag plugins the same way. **Apply** writes the plugin list and the folder
  order the launcher uses. It does not link or copy files into the game folder.
  The base game and a mod installed in `Data` are still read from there. A file
  of the same name in the mods folder is the one opened.

A profile is a name you type, plus the folder order and the plugin order on the
page. The name is one folder name, not a path.

- **Save** updates the open profile. **Add profile**, or Enter in the name, stores
  the same lists under that name in `profiles` next to the mods folder, and asks
  before it replaces one that already exists. There is no save-location picker.
  **Save backup** keeps a dated copy of the mod list and the load order.
  Lowering how many are kept asks before the oldest backups are deleted.
  The mods themselves stay. **Load backup** writes that copy into a profile.
  None of these copy mod files.
  A profile folder holds:
  - `modlist.txt` — one mod a line, in Mod Organizer 2's form, so MO2 can read it.
    `+` is enabled, `-` is disabled, and a separator is `-Name_separator`.
    Right-click a row for a separator above or below it. Double-click a separator to
    rename it. The winning mod is first in the file. The page shows that mod last.
  - `locks.txt` — the locked mods, one a line (MO2's list has no lock mark).
  - `plugins.txt` — plugins that are enabled, a `*` before the name.
  - `loadorder.txt` — every plugin on the page, first loaded first.
  - `note.txt` — the note on the profile.
  - `archives.txt` — archive names stored with the profile, one a line.
- **Load** puts that profile's mod list and load order on the page. It does not
  copy a mod. Profiles are saved only in the launcher's `profiles` folder. A
  profiles folder dropped on the path line (an older instance's) can be read and
  loaded, and nothing is written into it.

**Apply** and **Load** do not write the game `Data` folder. Loose files in the
launcher's Overwrite folder become a mod from the mod list's right-click menu,
**Make mod below**. The new mod sits under that row. The game folder is not
used. Reading another program's instance with `--mo2` stays read-only.

You can still drop an archive onto the Mods page. **Quick Install** opens.
OK uses the archive as it is. Manual lists the files, and `<data>` is the
folder that becomes the mod. Nothing is copied until OK, and it is not copied
into Data. The install runs in the background with a progress bar and a **Stop**
button; the rest of the Mods page and Play wait until it ends. After an install, a copy of the archive (or of a single file installed by
itself, such as a plugin) is kept in the launcher's `downloads` folder (the **Downloads**
tab). **Saves** is a tab on the right of the Mods page.

Script extenders (xNVSE, JIP LN, JohnnyGuitar and several smaller ones) are built into the
engine: their script functions run without the plugin `.dll` files, which NVForever never
loads. A mod that needs a plugin's engine patches, or a function not built yet, may not work.

## Building from source

Needs [Rust](https://rustup.rs) and Python 3.11+.

On Apple Silicon, use a native Rust toolchain and Xcode Command Line Tools. The command
below builds the macOS executable; it uses Metal and reads the same `Data` directory as
the Windows version. You don't need to run `FalloutNV.exe`. Settings, saves and logs on
macOS go in `~/Library/Application Support/NVForever`.

```bash
cd engine
cargo run --release --bin nvforever -- --data "<path to Fallout New Vegas>/Data"
```

The launcher is a separate program, from the repository root:

```bash
cargo build --release --locked -p nvf-launcher
```

The program is `target/release/nvforever-launcher` (`nvforever-launcher.exe` on Windows).

Experimental Android source builds: [docs/android.md](docs/android.md) (device qualification pending).

More: [docs/development.md](docs/development.md) (build, test, options, tools) ·
[docs/status.md](docs/status.md) (what's built and what's left) ·
[open issues](https://github.com/LootJunkieAzza/NVForever/issues) (the work to do).

## Community

Chat, questions and playtesting: [Discord](https://discord.gg/ECAY3KHFq).

## Bugs

Report bugs and differences from the original with the
[issue forms](https://github.com/LootJunkieAzza/NVForever/issues/new/choose). Crash
reports are written to `Documents\My Games\NVForever\logs`. Never attach game files.

## Contributing

Pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first: the clean-room
rules there decide what can be merged.

## Support

NVForever is free. If you'd like to support it: [ko-fi.com/lootjunkieazza](https://ko-fi.com/lootjunkieazza).
Donations buy nothing extra; you still need your own copy of the game.

## Licence

GPL-3.0-or-later; see [LICENSE](LICENSE) and [LEGAL.md](LEGAL.md#licence).
