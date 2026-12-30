$ErrorActionPreference = 'Stop'

$target = (New-Item -ItemType Directory -Force (Join-Path $PSScriptRoot '../../target')).FullName
$binary = Join-Path $target 'ritual-replay.exe'
$compiler = Get-Command rustc -ErrorAction SilentlyContinue
$rustc = if ($compiler) { $compiler.Source } else { Join-Path $env:USERPROFILE '.cargo/bin/rustc.exe' }
& $rustc -A dead_code --edition=2024 (Join-Path $PSScriptRoot 'ritual_replay.rs') -o $binary | Out-Host
if ($LASTEXITCODE -ne 0) { throw 'Could not compile Ritual replay' }
$binary
