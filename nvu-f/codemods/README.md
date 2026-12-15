# NVU-F's code mods

One folder a code mod, named by its id. Each is a package as
[`docs/design/code-mods.md`](../../docs/design/code-mods.md) §4 describes it: a `codemod.toml`
and either Lua scripts for the script host or a WebAssembly component.

| Folder | What it does | Checked |
|---|---|---|
| `nvuf-core` | Logs that NVU-F's code mods run; answers `NVUF_Build` in the console | Not yet: `build.sh` checks it after compiling; not run in the game |

## Rules

- A code mod uses the code mod API and nothing else. It never contains a mod's files or
  script text, and never an NVSE plugin `.dll`.
- Its script functions start with its own `function-prefix`. NVU-F's start with `NVUF_`.
- `tools/new-vegas-uncut/build.sh` checks every folder here with `fnvtool codemod check`
  and copies it into the build's `codemods` folder.

## Installing them

Copy a folder into NVForever's own `codemods` folder (`~/.local/share/nvforever/codemods/`
on Linux, `Documents\My Games\NVForever\codemods\` on Windows). A new code mod is off until
you turn it on in NVForever and accept its permissions.
