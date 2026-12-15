#!/usr/bin/env bash
# Builds NVU-F (New Vegas Uncut Forever) from source on Linux with the Rust compiler.
#
# Two ways to run it:
#   inside an NVU-F checkout:   tools/new-vegas-uncut/build.sh
#   from the kit:               ./build-nvu-f.sh      (this file beside nvu-f.patch)
#     The kit way clones NVForever at the commit NVU-F is based on into ./NVU-F-src and
#     applies nvu-f.patch to it, then builds there.
#
# What it builds (the commands are upstream's own, .github/workflows/release.yml):
#   cargo build --release --locked -p fnvtool -p nvf-launcher          (repository root)
#   cargo build --release --locked -p nvforever -p nvf-viewer          (engine/)
# Then it checks NVU-F's code mods with the fnvtool it built and puts everything in one
# folder under dist/.
#
# Options:
#   --check             say what the build needs and whether it is there, then stop
#   --only PART         fnvtool | tools | engine     (default: all of it)
#   --src DIR           build this checkout (no cloning)
#   --jobs N            how many compile jobs cargo runs at once
#   --out DIR           where the finished folder goes (default: <source>/dist)
#   --install-codemods  also copy NVU-F's code mods into NVForever's own codemods folder
#   -h, --help          this text
#
# It installs nothing and never uses sudo. It reads no game files.
set -euo pipefail

UPSTREAM="https://github.com/LootJunkieAzza/NVForever"
BASE="82dd533800764ff7154d8c9cd768c45b3391b785"   # upstream main (nightly), 2026-12-13, version 0.9.2

check_only=0; only="all"; src=""; jobs=""; out=""; install_codemods=0
while [ $# -gt 0 ]; do
    case "$1" in
        --check) check_only=1 ;;
        --only) only="${2:?--only needs fnvtool, tools or engine}"; shift ;;
        --src) src="${2:?--src needs a folder}"; shift ;;
        --jobs) jobs="${2:?--jobs needs a number}"; shift ;;
        --out) out="${2:?--out needs a folder}"; shift ;;
        --install-codemods) install_codemods=1 ;;
        -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $1  (see --help)" >&2; exit 2 ;;
    esac
    shift
done
case "$only" in all|fnvtool|tools|engine) ;; *) echo "--only takes fnvtool, tools or engine" >&2; exit 2 ;; esac

say()  { printf '\n== %s\n' "$*"; }
fail() { printf '\nSTOPPED: %s\n' "$*" >&2; exit 1; }

here="$(cd "$(dirname "$0")" && pwd)"

# ---------------------------------------------------------------- 1. what the build needs
say "1/5  Checking what the build needs"
missing=0; rust_missing=0
for tool in git cargo rustc cc pkg-config; do
    if command -v "$tool" >/dev/null 2>&1; then
        printf '  ok       %s\n' "$tool"
    else
        printf '  MISSING  %s\n' "$tool"; missing=1
        if [ "$tool" = cargo ] || [ "$tool" = rustc ]; then rust_missing=1; fi
    fi
done
if command -v rustc >/dev/null 2>&1; then printf '           %s\n' "$(rustc --version)"; fi

# The libraries Bevy and the launcher's window link (upstream: .github/scripts/linux-libs.sh),
# and OpenSSL, which the launcher's and the engine's downloads use (native-tls).
libs=()
case "$only" in
    fnvtool) ;;
    tools)   libs=(wayland-client xkbcommon openssl) ;;
    *)       libs=(alsa libudev wayland-client xkbcommon openssl) ;;
esac
libs_missing=0
if command -v pkg-config >/dev/null 2>&1; then
    for lib in ${libs[@]+"${libs[@]}"}; do
        if pkg-config --exists "$lib"; then printf '  ok       library %s\n' "$lib"
        else printf '  MISSING  library %s\n' "$lib"; libs_missing=1; fi
    done
fi

if [ "$rust_missing" = 1 ]; then
    cat <<'EOF'

  Rust is not installed. Install it with rustup (https://rustup.rs), then open a new terminal:
      curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
EOF
fi
if [ "$missing" = 1 ] || [ "$libs_missing" = 1 ]; then
    id=""; like=""
    [ -r /etc/os-release ] && { id="$(. /etc/os-release && echo "${ID:-}")"; like="$(. /etc/os-release && echo "${ID_LIKE:-}")"; }
    echo
    echo "  Install what is missing with your system's package manager. The whole set:"
    case " $id $like " in
        *" debian "*|*" ubuntu "*)
            echo "      sudo apt install git build-essential pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libssl-dev" ;;
        *" fedora "*|*" rhel "*)
            echo "      sudo dnf install git gcc pkgconf-pkg-config alsa-lib-devel systemd-devel wayland-devel libxkbcommon-devel openssl-devel" ;;
        *" arch "*)
            echo "      sudo pacman -S --needed git base-devel alsa-lib systemd-libs wayland libxkbcommon openssl" ;;
        *" suse "*|*" opensuse "*)
            echo "      sudo zypper install git gcc pkgconf-pkg-config alsa-devel libudev-devel wayland-devel libxkbcommon-devel libopenssl-devel" ;;
        *)
            echo "      git, a C compiler, pkg-config, and the development packages of:"
            echo "      ALSA, udev, Wayland (client), xkbcommon and OpenSSL" ;;
    esac
    echo "  (The Ubuntu names are upstream's own list plus libssl-dev; the others are the same libraries.)"
fi
if [ "$check_only" = 1 ]; then
    [ "$missing" = 0 ] && [ "$libs_missing" = 0 ] && { echo; echo "Everything the build needs is here."; exit 0; }
    exit 1
fi
[ "$missing" = 0 ] && [ "$libs_missing" = 0 ] || fail "something the build needs is missing (listed above)."

# ---------------------------------------------------------------- 2. the source
say "2/5  Getting the source"
if [ -z "$src" ]; then
    if [ -f "$here/../../NEW-VEGAS-UNCUT.md" ] && [ -f "$here/../../Cargo.toml" ]; then
        src="$(cd "$here/../.." && pwd)"                 # run from inside an NVU-F checkout
    else
        src="$here/NVU-F-src"                            # run from the kit
    fi
fi
if [ -f "$src/NEW-VEGAS-UNCUT.md" ] && [ -f "$src/Cargo.toml" ]; then
    echo "  using the NVU-F source in $src"
else
    patch="$here/nvu-f.patch"
    [ -f "$patch" ] || fail "no NVU-F source in $src and no nvu-f.patch beside this script."
    [ -e "$src" ] && [ -n "$(ls -A "$src" 2>/dev/null)" ] && fail "$src exists and is not an NVU-F source. Move it away or name another folder with --src."
    echo "  cloning NVForever at ${BASE:0:7} into $src"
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
say "3/5  Compiling (the first build takes a long time; later ones only rebuild what changed)"
case "$only" in
    fnvtool) echo "  fnvtool";                     cargo build --release --locked ${j[@]+"${j[@]}"} -p fnvtool ;;
    engine)  : ;;
    *)       echo "  fnvtool and the launcher";    cargo build --release --locked ${j[@]+"${j[@]}"} -p fnvtool -p nvf-launcher ;;
esac
case "$only" in
    all|engine) echo "  the engine (nvforever) and the viewer"
                (cd engine && cargo build --release --locked ${j[@]+"${j[@]}"} -p nvforever -p nvf-viewer) ;;
esac

# ---------------------------------------------------------------- 4. NVU-F's code mods
say "4/5  Checking NVU-F's code mods"
fnvtool="$src/target/release/fnvtool"
mods=()
for d in nvu-f/codemods/*/; do [ -f "${d}codemod.toml" ] && mods+=("${d%/}"); done
if [ ! -x "$fnvtool" ]; then
    echo "  skipped: fnvtool was not built in this run (--only engine)"
elif [ ${#mods[@]} -eq 0 ]; then
    echo "  none in nvu-f/codemods"
else
    for d in "${mods[@]}"; do
        if "$fnvtool" codemod check "$d" >"$src/target/codemod-check.log" 2>&1; then
            printf '  ok       %s\n' "$(basename "$d")"
        else
            printf '  FAILED   %s\n' "$(basename "$d")"; sed 's/^/           /' "$src/target/codemod-check.log"
            fail "a code mod did not pass fnvtool codemod check."
        fi
    done
fi

# ---------------------------------------------------------------- 5. one folder with everything
say "5/5  Putting the build together"
[ -n "$out" ] || out="$src/dist"
name="NVU-F-$version-$(uname -m)-linux"
dist="$out/$name"
mkdir -p "$dist"
copied=()
for b in target/release/fnvtool target/release/nvforever-launcher engine/target/release/nvforever engine/target/release/nvf-viewer; do
    if [ -x "$b" ]; then cp -f "$b" "$dist/"; copied+=("$(basename "$b")"); fi
done
rm -rf "$dist/schemas" "$dist/lang" "$dist/codemods" "$dist/docs"
cp -r schemas "$dist/schemas"
cp -r lang "$dist/lang"
cp -f README.md LICENSE LEGAL.md NEW-VEGAS-UNCUT.md tools/release/README-release.md "$dist/"
cp -f tools/release/nvforever.sh tools/release/nvf-viewer.sh "$dist/"
chmod +x "$dist/"*.sh
mkdir -p "$dist/docs/new-vegas-uncut" "$dist/codemods"
cp -f docs/new-vegas-uncut/*.md "$dist/docs/new-vegas-uncut/"
for d in ${mods[@]+"${mods[@]}"}; do cp -r "$d" "$dist/codemods/"; done

if [ "$install_codemods" = 1 ] && [ ${#mods[@]} -gt 0 ]; then
    nvf_home="${NVFOREVER_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/nvforever}"
    for d in "${mods[@]}"; do
        id="$(basename "$d")"
        mkdir -p "$nvf_home/codemods/$id"
        cp -rf "$d/." "$nvf_home/codemods/$id/"
        echo "  code mod $id copied to $nvf_home/codemods/$id (off until you turn it on in NVForever)"
    done
fi

echo
echo "DONE: $dist"
echo "  programs in it: ${copied[*]:-none}"
echo "  code mods in it: ${#mods[@]} (folder codemods/)"
if [ -x "$dist/nvforever" ]; then
    echo "  start the launcher:   \"$dist/nvforever-launcher\""
    echo "  or the game directly: \"$dist/nvforever.sh\" --data \"<your Fallout New Vegas folder>/Data\""
fi
