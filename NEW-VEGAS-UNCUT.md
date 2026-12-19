# Uncut Wastelands Forever (NVUW-F): the New Vegas Uncut mod list on NVForever

> **Unofficial.** This fork is not made or supported by the NVForever project or by the
> authors of the mods in the list. Please do not take its bugs to them.

**Status: forty local engine changes; builds on Linux and, cross-compiled, for Windows;
not yet played through.** This branch is NVForever upstream `main` at commit `35e88d78f`
(2026-12-18, version 0.10.0) plus the changes in
[`LOCAL-CHANGES.md`](docs/new-vegas-uncut/LOCAL-CHANGES.md) and the files listed below.
All 400 plugins of the list load (upstream stops at 255), and 2,336 of their 2,338 script
units that use the extenders compile from source. What is still open is listed in
[`CODE-MODS.md`](docs/new-vegas-uncut/CODE-MODS.md).

The fork was called New Vegas Uncut Forever (NVU-F) until 2026-12-18. The build scripts,
the dist folders (`NVU-F-<version>-…`), `nvu-f/` and the `NVU-F local change N` tags in
the code keep that name.

## What this fork is

The same kind of project as FadedLight's
[Forever Sunset](https://github.com/FadedLight/Forever-Sunset): NVForever plus local engine
fixes that make one mod list start and play, each fix written down with its evidence. The
charter in `CLAUDE.md` still holds: clean room, every claim tagged `[documented]`,
`[observed]` or `[hypothesis]`, no game data in the repository.

- The list's code mods and where each one stands:
  [`docs/new-vegas-uncut/CODE-MODS.md`](docs/new-vegas-uncut/CODE-MODS.md).
- Every local engine change, numbered, with its evidence and how it was checked:
  [`docs/new-vegas-uncut/LOCAL-CHANGES.md`](docs/new-vegas-uncut/LOCAL-CHANGES.md).
- NVU-F's own code mods: [`nvu-f/codemods/`](nvu-f/codemods/README.md).
- The list itself, as text (no mod files): [`nvu-f/modlist/`](nvu-f/modlist/README.md).
- Build on Linux: [`tools/new-vegas-uncut/build.sh`](tools/new-vegas-uncut/build.sh)
  (`--check` first says what it needs).
- Build for Windows on Linux (cross-compiling):
  [`tools/new-vegas-uncut/build-windows.sh`](tools/new-vegas-uncut/build-windows.sh)
  (`--gnu`, the default, with MinGW-w64; `--msvc` with cargo-xwin, upstream's target).
- Gather the list's text files into one small archive:
  [`collect.sh`](tools/new-vegas-uncut/collect.sh) on Linux,
  [`collect.ps1`](tools/new-vegas-uncut/collect.ps1) on Windows.

## What is not here, and never will be

- No game files and no mod files. You install the game and the mods yourself.
- No NVSE plugin `.dll`. NVForever never loads them: what a plugin's scripts need is built
  into the engine, and what a plugin patched in the original game has to be made again as
  an engine feature or as an NVForever code mod (`docs/codemods/README.md`).

## Install and play

1. `tools/new-vegas-uncut/build.sh --check`, install anything it lists, then
   `tools/new-vegas-uncut/build.sh`. The finished folder is `dist/NVU-F-<version>-x86_64-linux`.
   For Windows, `tools/new-vegas-uncut/build-windows.sh` on Linux makes
   `dist/NVU-F-<version>-x86_64-windows` and its `.zip`.
2. Start `nvforever-launcher` from that folder and point it at your game folder.

The list's profile and mod list are in [`nvu-f/modlist/`](nvu-f/modlist/README.md): install
the mods it names with Mod Organizer 2, keep the profile's plugin order, and start
NVForever on that MO2 instance ([`docs/mod-organizer-2.md`](docs/mod-organizer-2.md),
`--mo2`).

## Licence

GPL-3.0-or-later, as upstream; see [LICENSE](LICENSE) and [LEGAL.md](LEGAL.md). NVForever is
the work of the NVForever contributors. The mods in the list belong to their authors.
