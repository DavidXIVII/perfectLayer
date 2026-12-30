param([switch]$UpgradeFixture)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$app = Join-Path $root 'PoEOverlay'

$runtimeHelpers = git -C $root grep -n -E '[.](py|ps1)\b|PathBuf::from[(].*python|Command::new[(].*python' -- PoEOverlay/src PoEOverlay/settings-tauri/src
if ($LASTEXITCODE -eq 0) {
    $runtimeHelpers | Write-Output
    throw 'The release still depends on runtime helpers.'
}
if ($LASTEXITCODE -ne 1) { throw 'Could not audit the runtime sources' }

if ($UpgradeFixture) {
    $version = '0.0.0'
    $outputName = 'upgrade-fixture'
} else {
    $version = (node (Join-Path $PSScriptRoot 'release.mjs') --build-version).Trim()
    if ($LASTEXITCODE -ne 0 -or !$version) { throw 'Could not determine the build version' }
    $outputName = 'dist'
}
$output = (New-Item -Force -ItemType Directory -Path (Join-Path $app "target/$outputName")).FullName
$config = Join-Path $output 'installer-version.json'
@{version = $version} | ConvertTo-Json -Compress | Set-Content -LiteralPath $config -Encoding ascii
$target = Join-Path $app 'target/delivery'
$priorConfig = $env:TAURI_CONFIG
$priorTarget = $env:CARGO_TARGET_DIR
Push-Location -LiteralPath $app
try {
    $env:TAURI_CONFIG = Get-Content -Raw -LiteralPath $config
    $env:CARGO_TARGET_DIR = $target
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Windows release build failed' }
    $binary = Join-Path $target 'release/poe-overlay.exe'
    if ((Get-Item -LiteralPath $binary).VersionInfo.FileVersion -ne $version) {
        throw "Windows binary version does not match $version"
    }
    $priorPath = $env:PATH
    $priorData = $env:LOCALAPPDATA
    $smokeData = (New-Item -ItemType Directory -Path (Join-Path $target ('runtime-check-' + [guid]::NewGuid()))).FullName
    try {
        $env:PATH = Join-Path $env:SystemRoot 'System32'
        $env:LOCALAPPDATA = $smokeData
        $check = Start-Process -FilePath $binary -ArgumentList '--check-runtime' -WindowStyle Hidden -Wait -PassThru
        if ($check.ExitCode -ne 0) { throw "Native runtime check failed ($($check.ExitCode))" }
    } finally {
        $env:PATH = $priorPath
        $env:LOCALAPPDATA = $priorData
    }

    npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri bundle --bundles nsis --ci --no-binary-patching --config installer/windows.json --config $config
    if ($LASTEXITCODE -ne 0) { throw 'Tauri installer build failed' }
    $setup = Join-Path $target "release/bundle/nsis/CompanionIO_${version}_x64-setup.exe"
    Copy-Item -LiteralPath $setup -Destination (Join-Path $output 'CompanionIO-Setup.exe') -Force
    Copy-Item -LiteralPath $binary -Destination (Join-Path $output 'CompanionIO.exe') -Force
} finally {
    $env:TAURI_CONFIG = $priorConfig
    $env:CARGO_TARGET_DIR = $priorTarget
    Pop-Location
}
