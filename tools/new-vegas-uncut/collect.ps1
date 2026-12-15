# Gathers the small text files that describe an NVForever mod setup into one zip on the Desktop,
# so the list can be looked at without sending the mods themselves.
#
#   powershell -ExecutionPolicy Bypass -File collect.ps1
#   powershell -ExecutionPolicy Bypass -File collect.ps1 -NvfHome "D:\NVF-home" -Game "D:\Games\Fallout New Vegas"
#   powershell -ExecutionPolicy Bypass -File collect.ps1 -Mods "D:\MO2\mods"     (mods kept in another folder)
#
# It only reads. It changes nothing in the game folder, the mods or NVForever's own folder.
# It takes: the load order and profile text files, NVForever.ini (without its [Coop] section),
# the two newest logs, the names of the mod folders, the names of the files under every
# NVSE\plugins folder (with a .dll's version text), and the script, ini, UIO and code mod
# text files found there.
# It never takes: saves, .dll / .exe files, plugins or archives (.esp .esm .bsa), models,
# textures or sounds.
#
# Written for Windows PowerShell 5.1 and later.
param(
    [string]$NvfHome = "",
    [string]$Game = "",
    [string]$Mods = "",
    [string]$Out = ""
)
$ErrorActionPreference = 'Stop'

# NVForever's own folder: -NvfHome, else NVFOREVER_HOME, else Documents\My Games\NVForever.
if (-not $NvfHome) {
    if ($env:NVFOREVER_HOME) { $NvfHome = $env:NVFOREVER_HOME }
    else { $NvfHome = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'My Games\NVForever' }
}
if (-not (Test-Path -LiteralPath $NvfHome)) {
    throw "NVForever's folder was not found: $NvfHome   (name it with -NvfHome ""<folder>"")"
}

# The game folder: -Game, else [Game] Path= in NVForever.ini.
$ini = Join-Path $NvfHome 'NVForever.ini'
if (-not $Game -and (Test-Path -LiteralPath $ini)) {
    $section = ''
    foreach ($line in Get-Content -LiteralPath $ini) {
        $t = $line.Trim()
        if ($t -match '^\[(.+)\]$') { $section = $Matches[1]; continue }
        if ($section -ieq 'Game' -and $t -match '^Path\s*=\s*(.*)$') { $Game = $Matches[1].Trim(); break }
    }
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$work = Join-Path $env:TEMP "nvuf-collect-$stamp"
New-Item -ItemType Directory -Force -Path $work | Out-Null
$notes = New-Object System.Collections.Generic.List[string]
$notes.Add("collected $stamp with PowerShell $($PSVersionTable.PSVersion)")
$notes.Add("NVForever folder: $NvfHome")
$notes.Add("game folder: $Game")

$capList = 2MB
$capText = 512KB
$binary = @('.dll', '.exe', '.pdb', '.esp', '.esm', '.bsa', '.nif', '.dds', '.kf', '.ogg', '.wav', '.mp3', '.fos', '.7z', '.zip', '.rar')

# Copies one file into a folder under $work unless it is too big or a binary kind.
function Copy-Small([string]$File, [string]$DestDir, [int64]$MaxBytes) {
    $item = Get-Item -LiteralPath $File
    if ($item.Length -gt $MaxBytes) { return $false }
    if ($binary -contains $item.Extension.ToLower()) { return $false }
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
    Copy-Item -LiteralPath $File -Destination $DestDir -Force
    return $true
}

# 1. Load order, mod order and settings from NVForever's folder.
$homeOut = Join-Path $work 'home'
New-Item -ItemType Directory -Force -Path $homeOut | Out-Null
foreach ($name in 'plugins.txt', 'mod-order.txt') {
    $f = Join-Path $NvfHome $name
    if (Test-Path -LiteralPath $f) { Copy-Small $f $homeOut $capList | Out-Null } else { $notes.Add("not found: $name") }
}
if (Test-Path -LiteralPath $ini) {
    # Left out: the whole [Coop] section and any line that names a password, token or secret.
    $keep = New-Object System.Collections.Generic.List[string]
    $skip = $false
    foreach ($line in Get-Content -LiteralPath $ini) {
        $t = $line.Trim()
        if ($t -match '^\[(.+)\]$') { $skip = ($Matches[1] -ieq 'Coop') }
        if ($skip) { continue }
        if ($t -match '^[^=]*(password|token|secret)[^=]*=') { continue }
        $keep.Add($line)
    }
    Set-Content -LiteralPath (Join-Path $homeOut 'NVForever.ini') -Value $keep -Encoding UTF8
} else { $notes.Add('not found: NVForever.ini') }

# 2. Every profile's text files.
$profiles = Join-Path $NvfHome 'profiles'
$profileCount = 0
if (Test-Path -LiteralPath $profiles) {
    foreach ($p in Get-ChildItem -LiteralPath $profiles -Directory) {
        $profileCount++
        $dest = Join-Path $work ("profiles\p{0:d2}" -f $profileCount)
        New-Item -ItemType Directory -Force -Path $dest | Out-Null
        Set-Content -LiteralPath (Join-Path $dest '_profile-name.txt') -Value $p.Name -Encoding UTF8
        foreach ($f in Get-ChildItem -LiteralPath $p.FullName -File -Filter '*.txt') { Copy-Small $f.FullName $dest $capList | Out-Null }
    }
}
$notes.Add("profiles: $profileCount")

# 3. The two newest logs (a log over 20 MB gives its last 20,000 lines).
$logs = Join-Path $NvfHome 'logs'
if (Test-Path -LiteralPath $logs) {
    $logOut = Join-Path $work 'logs'
    New-Item -ItemType Directory -Force -Path $logOut | Out-Null
    $newest = Get-ChildItem -LiteralPath $logs -File | Sort-Object LastWriteTime -Descending | Select-Object -First 2
    foreach ($f in $newest) {
        if ($f.Length -le 20MB) { Copy-Item -LiteralPath $f.FullName -Destination $logOut -Force }
        else { Get-Content -LiteralPath $f.FullName -Tail 20000 | Set-Content -LiteralPath (Join-Path $logOut ($f.Name + '.tail.txt')) -Encoding UTF8 }
    }
    $notes.Add("logs taken: $(@($newest).Count)")
} else { $notes.Add('not found: logs folder') }

# 4. The folders that are read as Data: the game's Data, then each mod folder.
$roots = New-Object System.Collections.Generic.List[object]
if ($Game) {
    $data = Join-Path $Game 'Data'
    if (Test-Path -LiteralPath $data) { $roots.Add([pscustomobject]@{ Id = 'data'; Label = 'Data'; Path = (Get-Item -LiteralPath $data).FullName.TrimEnd('\') }) }
    else { $notes.Add("not found: $data") }
} else { $notes.Add('game folder unknown: name it with -Game "<folder>"') }
$modsDir = if ($Mods) { $Mods } else { Join-Path $NvfHome 'mods' }
if (Test-Path -LiteralPath $modsDir) {
    $n = 0
    foreach ($m in Get-ChildItem -LiteralPath $modsDir -Directory | Sort-Object Name) {
        $n++
        $roots.Add([pscustomobject]@{ Id = ('m{0:d4}' -f $n); Label = "mods\$($m.Name)"; Path = $m.FullName.TrimEnd('\') })
    }
    $notes.Add("mod folders: $n")
} else { $notes.Add('not found: mods folder') }
$roots | ForEach-Object { "$($_.Id)`t$($_.Label)" } | Set-Content -LiteralPath (Join-Path $work 'roots.txt') -Encoding UTF8

# 5. In each of those: names under NVSE\plugins, plugin names, and the small text files.
$listing = New-Object System.Collections.Generic.List[string]
$listing.Add("root`tfile`tbytes`tversion text (.dll only)")
$pluginNames = New-Object System.Collections.Generic.List[string]
$copied = 0
foreach ($r in $roots) {
    $destRoot = Join-Path $work "data\$($r.Id)"
    foreach ($f in Get-ChildItem -LiteralPath $r.Path -File -ErrorAction SilentlyContinue) {
        if ('.esp', '.esm' -contains $f.Extension.ToLower()) { $pluginNames.Add("$($r.Id)`t$($f.Name)") }
    }
    $nvse = Join-Path $r.Path 'NVSE\plugins'
    if (Test-Path -LiteralPath $nvse) {
        foreach ($f in Get-ChildItem -LiteralPath $nvse -Recurse -File -ErrorAction SilentlyContinue) {
            $rel = $f.FullName.Substring($r.Path.Length).TrimStart('\')
            $ver = ''
            if ($f.Extension -ieq '.dll') {
                $v = $f.VersionInfo
                $ver = (@($v.ProductName, $v.FileDescription, $v.FileVersion, $v.CompanyName) | Where-Object { $_ }) -join ' | '
            }
            $listing.Add("$($r.Id)`t$rel`t$($f.Length)`t$ver")
            $dest = Join-Path $destRoot (Split-Path -Parent $rel)
            if (Copy-Small $f.FullName $dest $capText) { $copied++ }
        }
    }
    foreach ($sub in 'NVSE\user_defined_functions', 'uio\public', 'uio\private') {
        $dir = Join-Path $r.Path $sub
        if (Test-Path -LiteralPath $dir) {
            foreach ($f in Get-ChildItem -LiteralPath $dir -Recurse -File -ErrorAction SilentlyContinue) {
                $rel = $f.FullName.Substring($r.Path.Length).TrimStart('\')
                $listing.Add("$($r.Id)`t$rel`t$($f.Length)`t")
                $dest = Join-Path $destRoot (Split-Path -Parent $rel)
                if (Copy-Small $f.FullName $dest $capText) { $copied++ }
            }
        }
    }
    $codeMods = Join-Path $r.Path 'NVForever\CodeMods'
    if (Test-Path -LiteralPath $codeMods) {
        foreach ($f in Get-ChildItem -LiteralPath $codeMods -Recurse -File -Filter 'codemod.toml' -ErrorAction SilentlyContinue) {
            $rel = $f.FullName.Substring($r.Path.Length).TrimStart('\')
            $listing.Add("$($r.Id)`t$rel`t$($f.Length)`t")
            if (Copy-Small $f.FullName (Join-Path $destRoot (Split-Path -Parent $rel)) $capText) { $copied++ }
        }
    }
}
$listing | Set-Content -LiteralPath (Join-Path $work 'nvse-files.txt') -Encoding UTF8
$pluginNames | Set-Content -LiteralPath (Join-Path $work 'plugin-files.txt') -Encoding UTF8
$notes.Add("files listed: $($listing.Count - 1); text files copied: $copied; plugin files named: $($pluginNames.Count)")

# 6. Code mods installed in NVForever's own folder (their manifests only).
$homeCodeMods = Join-Path $NvfHome 'codemods'
if (Test-Path -LiteralPath $homeCodeMods) {
    $n = 0
    foreach ($f in Get-ChildItem -LiteralPath $homeCodeMods -Recurse -File -Filter 'codemod.toml' -ErrorAction SilentlyContinue) {
        $n++
        Copy-Small $f.FullName (Join-Path $work ("codemods\c{0:d3}" -f $n)) $capText | Out-Null
    }
    $notes.Add("code mod manifests: $n")
}

$notes | Set-Content -LiteralPath (Join-Path $work 'summary.txt') -Encoding UTF8

# 7. One zip on the Desktop.
if (-not $Out) { $Out = Join-Path ([Environment]::GetFolderPath('Desktop')) "NVU-F-collect-$stamp.zip" }
if (Test-Path -LiteralPath $Out) { Remove-Item -LiteralPath $Out -Force }
Compress-Archive -Path (Join-Path $work '*') -DestinationPath $Out
Remove-Item -LiteralPath $work -Recurse -Force

$size = [math]::Round((Get-Item -LiteralPath $Out).Length / 1MB, 2)
Write-Host ""
Write-Host "Done: $Out  ($size MB)"
$notes | ForEach-Object { Write-Host "  $_" }
Write-Host "The logs name your folders, so they show your Windows user name. Open the zip and look before you send it."
