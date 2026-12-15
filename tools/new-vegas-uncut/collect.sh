#!/usr/bin/env bash
# Gathers the small text files that describe an NVForever mod setup into one .tar.gz, so the
# list can be looked at without sending the mods themselves. The Linux twin of collect.ps1.
#
#   ./collect.sh
#   ./collect.sh --home "/path/to/My Games/NVForever" --game "/path/to/Fallout New Vegas"
#   ./collect.sh --mods "/path/to/another/mods/folder"
#
# It only reads. It changes nothing in the game folder, the mods or NVForever's own folder.
# It takes: the load order and profile text files, NVForever.ini (without its [Coop] section),
# the two newest logs, the names of the mod folders, the names of the files under every
# NVSE/plugins folder (with a .dll's version text when `strings` is installed), and the
# script, ini, UIO and code mod text files found there, with the mods' Config/*.ini files.
# It never takes: saves, .dll / .exe files, plugins or archives (.esp .esm .bsa), models,
# textures or sounds.
#
# Options:
#   --home DIR   NVForever's own folder (default: $NVFOREVER_HOME, else
#                $XDG_DATA_HOME/nvforever, else ~/.local/share/nvforever)
#   --game DIR   the Fallout New Vegas folder (default: [Game] Path= in NVForever.ini)
#   --mods DIR   the mod folders (default: <home>/mods)
#   --out FILE   the archive to write (default: ./NVU-F-collect-<date>.tar.gz)
#   -h, --help   this text
set -euo pipefail

nvf_home=""; game=""; mods=""; out=""
while [ $# -gt 0 ]; do
    case "$1" in
        --home) nvf_home="${2:?--home needs a folder}"; shift ;;
        --game) game="${2:?--game needs a folder}"; shift ;;
        --mods) mods="${2:?--mods needs a folder}"; shift ;;
        --out)  out="${2:?--out needs a file name}"; shift ;;
        -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $1  (see --help)" >&2; exit 2 ;;
    esac
    shift
done

[ -n "$nvf_home" ] || nvf_home="${NVFOREVER_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/nvforever}"
if [ ! -d "$nvf_home" ]; then
    echo "NVForever's folder was not found: $nvf_home" >&2
    echo "Name it with --home \"<folder>\" (the folder that holds NVForever.ini, mods and logs)." >&2
    exit 1
fi
nvf_home="$(cd "$nvf_home" && pwd)"

# First entry of a folder whose name matches, whatever its letter case.
ci() { find "$1" -maxdepth 1 -iname "$2" -print -quit 2>/dev/null; }

# The game folder: --game, else [Game] Path= in NVForever.ini.
ini="$(ci "$nvf_home" 'NVForever.ini')"
if [ -z "$game" ] && [ -n "$ini" ]; then
    game="$(awk '
        { sub(/\r$/, "") }
        /^[ \t]*\[/ { s = tolower($0); gsub(/[][ \t]/, "", s); next }
        s == "game" && tolower($0) ~ /^[ \t]*path[ \t]*=/ { sub(/^[^=]*=[ \t]*/, ""); print; exit }
    ' "$ini")"
fi

stamp="$(date +%Y%m%d-%H%M%S)"
work="$(mktemp -d "${TMPDIR:-/tmp}/nvuf-collect-XXXXXX")"
trap 'rm -rf "$work"' EXIT
notes="$work/summary.txt"
{
    echo "collected $stamp on $(uname -sm)"
    echo "NVForever folder: $nvf_home"
    echo "game folder: ${game:-unknown}"
} > "$notes"

is_binary() {
    case "$(printf '%s' "${1##*.}" | tr 'A-Z' 'a-z')" in
        dll|exe|pdb|esp|esm|bsa|nif|dds|kf|ogg|wav|mp3|fos|7z|zip|rar|so) return 0 ;;
    esac
    return 1
}
# copy_small FILE DEST_DIR MAX_BYTES: copies unless too big or a binary kind.
copy_small() {
    local size
    size="$(stat -c %s "$1" 2>/dev/null || echo 0)"
    [ "$size" -le "$3" ] || return 1
    is_binary "$1" && return 1
    mkdir -p "$2"
    cp -f "$1" "$2/"
}

# 1. Load order, mod order, code mod choices and settings from NVForever's folder.
mkdir -p "$work/home"
for name in plugins.txt mod-order.txt codemods.txt codemods.ini; do
    f="$(ci "$nvf_home" "$name")"
    if [ -n "$f" ]; then copy_small "$f" "$work/home" 2097152 || true; else echo "not found: $name" >> "$notes"; fi
done
if [ -n "$ini" ]; then
    # Left out: the whole [Coop] section and any line that names a password, token or secret.
    awk '
        { line = $0; sub(/\r$/, "", line) }
        line ~ /^[ \t]*\[/ { s = tolower(line); gsub(/[][ \t]/, "", s); skip = (s == "coop") }
        skip { next }
        { key = tolower(line); sub(/=.*/, "", key) }
        line ~ /=/ && key ~ /(password|token|secret)/ { next }
        { print line }
    ' "$ini" > "$work/home/NVForever.ini"
else
    echo "not found: NVForever.ini" >> "$notes"
fi

# 2. Every profile's text files.
n=0
profiles="$(ci "$nvf_home" 'profiles')"
if [ -n "$profiles" ]; then
    while IFS= read -r -d '' p; do
        n=$((n + 1)); dest="$work/profiles/$(printf 'p%02d' "$n")"
        mkdir -p "$dest"
        basename "$p" > "$dest/_profile-name.txt"
        while IFS= read -r -d '' f; do copy_small "$f" "$dest" 2097152 || true; done \
            < <(find "$p" -maxdepth 1 -type f -iname '*.txt' -print0)
    done < <(find "$profiles" -mindepth 1 -maxdepth 1 -type d -print0 | sort -z)
fi
echo "profiles: $n" >> "$notes"

# 3. The two newest logs (a log over 20 MB gives its last 20,000 lines).
logs="$(ci "$nvf_home" 'logs')"
if [ -n "$logs" ]; then
    mkdir -p "$work/logs"; n=0
    while IFS= read -r f; do
        [ -n "$f" ] || continue
        n=$((n + 1))
        if [ "$(stat -c %s "$f")" -le 20971520 ]; then cp -f "$f" "$work/logs/"
        else tail -n 20000 "$f" > "$work/logs/$(basename "$f").tail.txt"; fi
    done < <(find "$logs" -maxdepth 1 -type f -printf '%T@\t%p\n' | sort -rn | head -2 | cut -f2-)
    echo "logs taken: $n" >> "$notes"
else
    echo "not found: logs folder" >> "$notes"
fi

# 4. The folders that are read as Data: the game's Data, then each mod folder.
: > "$work/roots.txt"
root_ids=(); root_paths=()
if [ -n "$game" ] && [ -d "$game" ]; then
    data="$(ci "$game" 'Data')"
    if [ -n "$data" ]; then root_ids+=("data"); root_paths+=("$data"); printf 'data\tData\n' >> "$work/roots.txt"
    else echo "not found: a Data folder in $game" >> "$notes"; fi
else
    echo "game folder unknown or missing: name it with --game \"<folder>\"" >> "$notes"
fi
[ -n "$mods" ] || mods="$(ci "$nvf_home" 'mods')"
n=0
if [ -n "$mods" ] && [ -d "$mods" ]; then
    while IFS= read -r -d '' m; do
        n=$((n + 1)); id="$(printf 'm%04d' "$n")"
        root_ids+=("$id"); root_paths+=("$m"); printf '%s\tmods/%s\n' "$id" "$(basename "$m")" >> "$work/roots.txt"
    done < <(find "$mods" -mindepth 1 -maxdepth 1 -type d -print0 | sort -z)
    echo "mod folders: $n" >> "$notes"
else
    echo "not found: mods folder" >> "$notes"
fi

# 5. In each of those: names under NVSE/plugins, plugin names, and the small text files.
#    Folder names are matched whatever their letter case (NVSE, nvse, Plugins ...).
printf 'root\tfile\tbytes\tversion text (.dll only)\n' > "$work/nvse-files.txt"
: > "$work/plugin-files.txt"
have_strings=0; command -v strings >/dev/null 2>&1 && have_strings=1
listed=0; copied=0
dll_version() {
    [ "$have_strings" = 1 ] || return 0
    strings -el -n 1 "$1" 2>/dev/null | awk '
        function key(t) { return t == "ProductName" || t == "FileDescription" || t == "FileVersion" || t == "CompanyName" }
        want && !key($0) { if (out != "") out = out " | "; out = out $0; want = 0; next }
        key($0) { want = 1 }
        END { print out }'
}
i=0
while [ "$i" -lt "${#root_ids[@]}" ]; do
    id="${root_ids[$i]}"; root="${root_paths[$i]}"; i=$((i + 1))
    while IFS= read -r -d '' f; do
        printf '%s\t%s\n' "$id" "$(basename "$f")" >> "$work/plugin-files.txt"
    done < <(find "$root" -maxdepth 1 -type f \( -iname '*.esp' -o -iname '*.esm' \) -print0 | sort -z)
    while IFS= read -r -d '' f; do
        rel="${f#"$root"/}"
        ver=""
        case "$(printf '%s' "${f##*.}" | tr 'A-Z' 'a-z')" in dll) ver="$(dll_version "$f")" ;; esac
        printf '%s\t%s\t%s\t%s\n' "$id" "$rel" "$(stat -c %s "$f")" "$ver" >> "$work/nvse-files.txt"
        listed=$((listed + 1))
        if copy_small "$f" "$work/data/$id/$(dirname "$rel")" 524288; then copied=$((copied + 1)); fi
    done < <(find "$root" -type f \( -ipath '*/nvse/plugins/*' -o -ipath '*/nvse/user_defined_functions/*' \
                 -o -ipath '*/uio/public/*' -o -ipath '*/uio/private/*' -o -ipath '*/config/*.ini' \
                 -o -ipath '*/nvforever/codemods/*/codemod.toml' \) -print0 2>/dev/null | sort -z)
done
echo "files listed: $listed; text files copied: $copied; plugin files named: $(wc -l < "$work/plugin-files.txt")" >> "$notes"
[ "$have_strings" = 1 ] || echo "strings is not installed: no .dll version text" >> "$notes"

# 6. Code mods installed in NVForever's own folder (their manifests only).
codemods="$(ci "$nvf_home" 'codemods')"
if [ -n "$codemods" ]; then
    n=0
    while IFS= read -r -d '' f; do
        n=$((n + 1)); copy_small "$f" "$work/codemods/$(printf 'c%03d' "$n")" 524288 || true
    done < <(find "$codemods" -type f -iname 'codemod.toml' -print0 | sort -z)
    echo "code mod manifests: $n" >> "$notes"
fi

# 7. One archive.
[ -n "$out" ] || out="$PWD/NVU-F-collect-$stamp.tar.gz"
tar -czf "$out" -C "$work" .
echo
echo "Done: $out  ($(du -h "$out" | cut -f1))"
sed 's/^/  /' "$notes"
echo "The logs name your folders, so they show your user name. Look inside before you send it:"
echo "  tar -tzf \"$out\" | less"
