# The New Vegas Uncut Forever list, as text

This folder holds what defines the list and nothing that belongs to anyone else.

## What goes here

- `profile/`: the launcher profile's text files, as the launcher's Mods page saves them
  (`README.md`, "Mods"): `modlist.txt` (the mod folders and their order), `plugins.txt`
  (enabled plugins), `loadorder.txt` (every plugin, in order), `locks.txt`, `archives.txt`,
  `note.txt`.
- `mods.csv`: one line a mod: the folder name used in `modlist.txt`, the mod's name, its
  version, its author, and the page it is downloaded from.
- `settings/`: the list's own NVForever settings and presets.

## What is here now

- `profile/`: the MO2 profile `NVU-F` the list was built in (Mod Organizer 2 writes the same
  file names; the launcher reads an MO2 profile with `--mo2`): `modlist.txt` (545 mods on,
  highest priority first, as MO2 writes it), `plugins.txt` (350 plugins on, in load
  order), `loadorder.txt`, `archives.txt`, `lockedorder.txt`, `locks.txt`, `note.txt`.
- `mods.csv`: the 545 mods on, lowest priority first. Version and page come from each
  mod's `meta.ini`, or for a folder without one from its Nexus download name
  (`Name-<id>-<version>-<time>`); 44 manual installs have neither. The author column is
  empty: `meta.ini` does not record it.

## Notes on this list

- 349 of the 350 plugins can load: `RideableCreatureFO3.esp` needs `Fallout3.esm`, which
  the list does not install, so the engine leaves it out (it says so in its log). Turn it
  off, or install Tale of Two Wastelands' masters, to silence that line.
- More than 255 plugins load only with this fork (local change 1,
  [`LOCAL-CHANGES.md`](../../docs/new-vegas-uncut/LOCAL-CHANGES.md)). Upstream NVForever
  loads the first 255 that can load and leaves out the other 94.
- Keep the profile's own order. A `plugins.txt` written by another sorter for NVForever had
  `The Mod Configuration Menu.esp` 361st, past the 255th, and every MCM mod then said
  "Required mod files missing!". In this profile it is 83rd.
- JIP's Companion Command & Control shows "more than 139 active plugins" when
  `GetNumLoadedMods` is over 139: its own script's check, a warning from the original
  setup's file-handle limit. NVForever has no such limit; the message can be closed.
- `NPCs Sprint kNVSE - ESPless (TOTNW2` is the variant for a setup with the TOTNW2 plugins:
  its animation conditions name a form list (`TNWArmorListAll`) that no plugin of this list
  has, so those two overrides never apply, here and [hypothesis] in the original. A variant
  made for a list without TOTNW2, if its page has one, would apply.
- `NV Animated Vending Machines Patch`'s Script Runner file sets a global
  (`zNechiVMUsePreWar`) that no plugin of the list has; that one line is skipped.

## What never goes here

- Mod files of any kind: plugins, archives, models, textures, sounds, scripts, `.dll`.
  A mod is named and linked to, never copied. `.gitignore` already refuses most of these.
- Game files and saves.
- The text of a mod's scripts. Notes about a script give function names and counts only.
