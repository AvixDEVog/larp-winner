# Names the game's folder (the one holding game_scarlett_master.exe) in game-dir.txt, in the package's
# folder. Started by configure.cmd.
#
#   configure.cmd                 asks for the folder: type it, paste it, or drag the folder (or
#                                 game_scarlett_master.exe itself) into the window and press Enter
#   configure.cmd -GameDir D:\GTA6
#   or drag the game's folder onto configure.cmd in Explorer
# (larp-winner: dragging, the exe itself as an answer, and asking again after a wrong answer.)
param([string]$GameDir)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $PSScriptRoot
$exe = 'game_scarlett_master.exe'

# The folder an answer names, or nothing: quotes and blanks off, the exe itself stands for its folder.
function Find-GameDir([string]$text) {
    $text = "$text".Trim().Trim('"').Trim("'").Trim()
    if (-not $text) { return $null }
    if ((Split-Path -Leaf $text) -eq $exe) { $text = Split-Path -Parent $text }
    if (-not $text) { return $null }
    if (Test-Path -LiteralPath (Join-Path $text $exe)) { return (Resolve-Path -LiteralPath $text).Path }
    return $null
}

if ($GameDir) {
    $found = Find-GameDir $GameDir
    if (-not $found) { throw "no $exe in $GameDir" }
} else {
    Write-Host "Folder of the game (the one with $exe)."
    Write-Host 'Type or paste it, or drag the folder from Explorer into this window, then press Enter.'
    while ($true) {
        $answer = Read-Host 'Game folder'
        $found = Find-GameDir $answer
        if ($found) { break }
        Write-Host "no $exe in that folder; try again (Ctrl+C stops)"
    }
}

$file = Join-Path $here 'game-dir.txt'
$found | Set-Content -Encoding utf8 $file
Write-Host "game folder: $found"
Write-Host 'now start play.cmd'
