#!/usr/bin/env bash
# Builds NVU-F (New Vegas Uncut Forever) for Windows (x86_64) on Linux by cross-compiling.
#
# Two ways to run it:
#   inside an NVU-F checkout:   tools/new-vegas-uncut/build-windows.sh
#   from the kit:               ./build-nvu-f-windows.sh   (this file beside nvu-f.patch)
#     The kit way clones NVForever at the commit NVU-F is based on into ./NVU-F-src and
#     applies nvu-f.patch to it, then builds there (as build-nvu-f.sh does).
#
# Two toolchains (pick one):
#   --gnu    (default) the MinGW-w64 toolchain, target x86_64-pc-windows-gnu.
#            Needs: rustup target add x86_64-pc-windows-gnu, and x86_64-w64-mingw32-gcc
#            (Arch: mingw-w64-gcc; Debian/Ubuntu: gcc-mingw-w64-x86-64; Fedora: mingw64-gcc).
#            Nothing is downloaded. The .exe files need no DLLs beside them (static runtime).
#   --msvc   the target upstream's own Windows releases use, x86_64-pc-windows-msvc, through
#            cargo-xwin (cargo install --locked cargo-xwin; clang, lld). cargo-xwin downloads
#            Microsoft's C runtime and Windows SDK on its first run, under Microsoft's license:
#            pass --accept-msvc-license to say you accept it, or the script stops first.
#
# What it builds (upstream's commands, .github/workflows/nightly.yml, with the target):
#   fnvtool and nvf-launcher (repository root), nvforever and nvf-viewer (engine/).
# Then it puts everything in one folder under dist/ and zips it (zip or 7z when there).
#
# Options:
#   --gnu | --msvc            the toolchain (default --gnu)
#   --accept-msvc-license     with --msvc: you accept Microsoft's CRT/SDK license
#   --only PART               tools | engine   (default: both)
#   --src DIR                 build this checkout (no cloning)
#   --jobs N                  how many compile jobs cargo runs at once
#   --out DIR                 where the finished folder goes (default: <source>/dist)
#   --no-zip                  leave the folder unzipped
#   --keep-debug              with --gnu: leave the debug info in the .exe files (MinGW puts it
#                             inside them, several hundred MB each; upstream's MSVC builds keep
#                             it apart in .pdb files). By default the copies in dist are stripped
#                             of it with x86_64-w64-mingw32-strip --strip-debug (symbols stay).
#   -h, --help                this text
#
# It installs nothing and never uses sudo. It reads no game files.
set -euo pipefail

UPSTREAM="https://github.com/LootJunkieAzza/NVForever"
BASE="82dd533800764ff7154d8c9cd768c45b3391b785"   # upstream main (nightly), 2026-12-13, version 0.9.2

kind="gnu"; accept=0; only="all"; src=""; jobs=""; out=""; zip=1; keep_debug=0
while [ $# -gt 0 ]; do
    case "$1" in
        --gnu) kind="gnu" ;;
        --msvc) kind="msvc" ;;
        --accept-msvc-license) accept=1 ;;
        --only) only="${2:?--only needs tools or engine}"; shift ;;
        --src) src="${2:?--src needs a folder}"; shift ;;
        --jobs) jobs="${2:?--jobs needs a number}"; shift ;;
        --out) out="${2:?--out needs a folder}"; shift ;;
        --no-zip) zip=0 ;;
        --keep-debug) keep_debug=1 ;;
        -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $1  (see --help)" >&2; exit 2 ;;
    esac
    shift
done
case "$only" in all|tools|engine) ;; *) echo "--only takes tools or engine" >&2; exit 2 ;; esac

say()  { printf '\n== %s\n' "$*"; }
fail() { printf '\nSTOPPED: %s\n' "$*" >&2; exit 1; }
here="$(cd "$(dirname "$0")" && pwd)"

if [ "$kind" = gnu ]; then target="x86_64-pc-windows-gnu"; else target="x86_64-pc-windows-msvc"; fi

# ---------------------------------------------------------------- 1. what the build needs
say "1/4  Checking what the cross build needs ($target)"
need=(git cargo rustc rustup)
[ "$kind" = gnu ] && need+=(x86_64-w64-mingw32-gcc x86_64-w64-mingw32-g++ x86_64-w64-mingw32-strip)
[ "$kind" = msvc ] && need+=(cargo-xwin clang lld-link)
missing=0
for tool in "${need[@]}"; do
    if command -v "$tool" >/dev/null 2>&1; then printf '  ok       %s\n' "$tool"
    else printf '  MISSING  %s\n' "$tool"; missing=1; fi
done
if command -v rustup >/dev/null 2>&1; then
    if rustup target list --installed | grep -qx "$target"; then printf '  ok       rust target %s\n' "$target"
    else printf '  MISSING  rust target %s   (rustup target add %s)\n' "$target" "$target"; missing=1; fi
fi
[ "$missing" = 0 ] || fail "something the cross build needs is missing (listed above)."
if [ "$kind" = msvc ] && [ "$accept" != 1 ]; then
    fail "--msvc downloads Microsoft's C runtime and Windows SDK (cargo-xwin) under Microsoft's license. Run again with --accept-msvc-license if you accept it, or use --gnu."
fi

# ---------------------------------------------------------------- 2. the source
say "2/4  Getting the source"
if [ -z "$src" ]; then
    if [ -f "$here/../../NEW-VEGAS-UNCUT.md" ] && [ -f "$here/../../Cargo.toml" ]; then
        src="$(cd "$here/../.." && pwd)"
    else
        src="$here/NVU-F-src"
    fi
fi
if [ -f "$src/NEW-VEGAS-UNCUT.md" ] && [ -f "$src/Cargo.toml" ]; then
    echo "  using the NVU-F source in $src"
else
    patch="$here/nvu-f.patch"
    [ -f "$patch" ] || fail "no NVU-F source in $src and no nvu-f.patch beside this script."
    [ -e "$src" ] && [ -n "$(ls -A "$src" 2>/dev/null)" ] && fail "$src exists and is not an NVU-F source. Move it away or name another folder with --src."
    echo "  cloning NVForever at ${BASE:0:9} into $src"
    git init -q "$src"
    git -C "$src" remote add origin "$UPSTREAM"
    git -C "$src" fetch -q --depth 1 origin "$BASE"
    git -C "$src" checkout -q -b new-vegas-uncut FETCH_HEAD
    echo "  applying nvu-f.patch"
    git -C "$src" apply --whitespace=nowarn "$patch"
    [ -f "$src/NEW-VEGAS-UNCUT.md" ] || fail "the patch did not apply as expected."
fi
cd "$src"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
echo "  NVForever version $version, NVU-F files present"

# ---------------------------------------------------------------- 3. compiling
j=(); [ -n "$jobs" ] && j=(-j "$jobs")
if [ "$kind" = gnu ]; then
    build=(cargo build)
    # MinGW: the linker by name, and its C runtime linked in, so the .exe files run alone.
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="x86_64-w64-mingw32-gcc"
    export CC_x86_64_pc_windows_gnu="x86_64-w64-mingw32-gcc"
    export CXX_x86_64_pc_windows_gnu="x86_64-w64-mingw32-g++"
    export AR_x86_64_pc_windows_gnu="x86_64-w64-mingw32-ar"
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS:-} -C target-feature=+crt-static -C link-arg=-static -C link-arg=-static-libgcc -C link-arg=-static-libstdc++"
else
    build=(cargo xwin build)
fi
say "3/4  Compiling for $target (the first build takes a long time; later ones only rebuild what changed)"
case "$only" in
    all|tools) echo "  fnvtool and the launcher"
               "${build[@]}" --release --locked --target "$target" ${j[@]+"${j[@]}"} -p fnvtool -p nvf-launcher ;;
esac
case "$only" in
    all|engine) echo "  the engine (nvforever) and the viewer"
                (cd engine && "${build[@]}" --release --locked --target "$target" ${j[@]+"${j[@]}"} -p nvforever -p nvf-viewer) ;;
esac

# ---------------------------------------------------------------- 4. one folder with everything
say "4/4  Putting the build together"
[ -n "$out" ] || out="$src/dist"
name="NVU-F-$version-x86_64-windows"
[ "$kind" = msvc ] && name="$name-msvc"
dist="$out/$name"
mkdir -p "$dist"
copied=()
for b in "target/$target/release/fnvtool.exe" "target/$target/release/nvforever-launcher.exe" \
         "engine/target/$target/release/nvforever.exe" "engine/target/$target/release/nvf-viewer.exe"; do
    if [ -f "$b" ]; then cp -f "$b" "$dist/"; copied+=("$(basename "$b")"); fi
done
if [ "$kind" = gnu ] && [ "$keep_debug" = 0 ]; then
    for e in ${copied[@]+"${copied[@]}"}; do x86_64-w64-mingw32-strip --strip-debug "$dist/$e"; done
    echo "  debug info stripped from the copies in $dist (--keep-debug leaves it)"
fi
rm -rf "$dist/schemas" "$dist/lang" "$dist/codemods" "$dist/docs"
cp -r schemas "$dist/schemas"
cp -r lang "$dist/lang"
cp -f README.md LICENSE LEGAL.md NEW-VEGAS-UNCUT.md tools/release/README-release.md "$dist/"
cp -f tools/release/nvforever.cmd tools/release/nvf-viewer.cmd "$dist/"
mkdir -p "$dist/docs/new-vegas-uncut" "$dist/codemods"
cp -f docs/new-vegas-uncut/*.md "$dist/docs/new-vegas-uncut/"
for d in nvu-f/codemods/*/; do [ -f "${d}codemod.toml" ] && cp -r "${d%/}" "$dist/codemods/"; done
# The code mods are checked by the Linux build (build.sh runs fnvtool codemod check); a
# Windows fnvtool.exe cannot run here.
if [ "$zip" = 1 ]; then
    if command -v 7z >/dev/null 2>&1; then (cd "$out" && rm -f "$name.zip" && 7z a -tzip "$name.zip" "$name" >/dev/null)
    elif command -v zip >/dev/null 2>&1; then (cd "$out" && rm -f "$name.zip" && zip -qr "$name.zip" "$name")
    else echo "  no 7z or zip here: the folder is left unzipped"; zip=0; fi
fi

echo
echo "DONE: $dist"
echo "  programs in it: ${copied[*]:-none}"
[ "$zip" = 1 ] && echo "  zipped:         $out/$name.zip"
echo "  on Windows: unpack it outside the game folder and run nvforever-launcher.exe (or nvforever.exe)"
