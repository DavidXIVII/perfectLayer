param(
    [string]$Installer = 'PoEOverlay/target/dist/CompanionIO-Setup.exe',
    [string]$PreviousInstaller,
    [switch]$ProbeRunningApp,
    [switch]$SkipSettingsWebView
)

$ErrorActionPreference = 'Stop'
$setup = (Resolve-Path -LiteralPath $Installer).Path
$candidateBinary = Join-Path (Split-Path -Parent $setup) 'CompanionIO.exe'
$candidateHash = $null
if ($PreviousInstaller -or (Test-Path -LiteralPath $candidateBinary -PathType Leaf)) {
    $candidateHash = (Get-FileHash -LiteralPath $candidateBinary).Hash
}
if (($ProbeRunningApp -or $PreviousInstaller) -and (Get-Process -Name 'poe-overlay' -ErrorAction SilentlyContinue)) {
    throw 'Close existing CompanionIO processes before running the running-app test.'
}
if ($PreviousInstaller) {
    $previousSetup = (Resolve-Path -LiteralPath $PreviousInstaller).Path
    $ProbeRunningApp = $true
}
$registryRoots = @(
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall',
    'HKCU:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'
)
foreach ($key in $registryRoots) {
    if (Get-ItemProperty -Path "$key\*" -ErrorAction SilentlyContinue | Where-Object DisplayName -eq 'CompanionIO') {
        throw 'Run this installer test on an account without an existing CompanionIO installation.'
    }
}

$target = (Resolve-Path -LiteralPath 'PoEOverlay/target').Path
$test = (New-Item -ItemType Directory -Path (Join-Path $target ('installer-check-' + [guid]::NewGuid()))).FullName
$install = Join-Path $test 'App'
$data = (New-Item -ItemType Directory -Path (Join-Path $test 'LocalData/CompanionIO')).FullName
$localData = Split-Path -Parent $data
$preferences = @{
    'CompanionIO/shortcuts.json' = '{"settings":"Ctrl+C","scan":"Ctrl+7","tooltip":"Ctrl+Shift+Z","quickRegex":"Ctrl+Shift+R"}'
    'CompanionIO/Cache/Prices/poe-overlay.stash-display.json' = '{"minimum":17,"breakdown":false}'
    'PoEOverlay/regex-library.json' = '{"Upgrade search":"quantity"}'
    'PoEOverlay/regex-windows.json' = '{"Upgrade set":{"enabled":true,"rows":["Upgrade search"],"position":[5,10]}}'
    'PoEOverlay/quick-regex-picker.json' = '[20,30]'
}
foreach ($entry in $preferences.GetEnumerator()) {
    $path = Join-Path $localData $entry.Key
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path) | Out-Null
    Set-Content -LiteralPath $path -Encoding ascii -Value $entry.Value
}

function Assert-Preferences {
    foreach ($entry in $preferences.GetEnumerator()) {
        if ((Get-Content -Raw -LiteralPath (Join-Path $localData $entry.Key)).Trim() -cne $entry.Value) {
            throw "Installer changed $($entry.Key)."
        }
    }
}

function Invoke-SilentSetup($package, $attempt) {
    $result = Start-Process -FilePath $package -ArgumentList "/S /D=$install" -WindowStyle Hidden -PassThru
    if (!$result.WaitForExit(120000)) {
        Stop-Process -Id $result.Id
        $result.WaitForExit()
        throw "Silent Setup timed out during $attempt."
    }
    return $result.ExitCode
}
$priorData = $env:LOCALAPPDATA
$backupRoot = Join-Path $localData 'CompanionIO-UpgradeBackups'
$uninstaller = Join-Path $install 'uninstall.exe'
$runningApp = $null
try {
    $env:LOCALAPPDATA = $localData
    $attempts = @('install', 'reinstall')
    if ($ProbeRunningApp) { $attempts += 'running-app reinstall' }
    if ($PreviousInstaller) { $attempts = @('install', 'running-app upgrade', 'reinstall') }
    $exe = Join-Path $install 'poe-overlay.exe'
    foreach ($attempt in $attempts) {
        $attemptSetup = $setup
        if ($PreviousInstaller -and $attempt -eq 'install') { $attemptSetup = $previousSetup }
        if ($attempt -like 'running-app *') {
            $before = (Get-FileHash -LiteralPath $exe).Hash
            $beforeVersion = (Get-Item -LiteralPath $exe).VersionInfo.FileVersion
            if ($PreviousInstaller -and $before -eq $candidateHash) {
                throw 'The previous installer already contains the candidate binary.'
            }
            if ($PreviousInstaller) {
                Set-Content -LiteralPath $backupRoot -Value 'Blocked backup directory'
                try {
                    $blockedExitCode = Invoke-SilentSetup $setup 'blocked-backup check'
                    if ($blockedExitCode -eq 0 -or (Get-FileHash -LiteralPath $exe).Hash -ne $before) {
                        throw 'Setup did not preserve the old executable when backup was blocked.'
                    }
                    Assert-Preferences
                } finally {
                    Remove-Item -LiteralPath $backupRoot
                }
            }
            $runningApp = Start-Process -FilePath $exe -PassThru
            if ($runningApp.WaitForExit(2000)) { throw "CompanionIO exited before $attempt." }
        }

        $setupExitCode = Invoke-SilentSetup $attemptSetup $attempt
        if ($setupExitCode -ne 0) { throw "$attempt failed ($setupExitCode)" }
        if ($attempt -like 'running-app *') {
            if (!$runningApp.HasExited) { throw "$attempt left the original process running." }
            if ($PreviousInstaller) {
                $afterVersion = (Get-Item -LiteralPath $exe).VersionInfo.FileVersion
                if ($afterVersion -eq $beforeVersion) { throw "Upgrade left the installed version at $beforeVersion." }
                Write-Output "Installed version changed from $beforeVersion to $afterVersion."
                $snapshot = @(Get-ChildItem -LiteralPath $backupRoot -Directory)
                if ($snapshot.Count -ne 1 -or !(Test-Path -LiteralPath (Join-Path $snapshot[0].FullName 'COMPLETE'))) {
                    throw 'Setup did not create a completed pre-upgrade snapshot.'
                }
                $savedExe = Join-Path $snapshot[0].FullName 'App/poe-overlay.exe'
                if ((Get-FileHash -LiteralPath $savedExe).Hash -ne $before) {
                    throw 'The snapshot does not contain the previous executable.'
                }
                foreach ($entry in $preferences.GetEnumerator()) {
                    if ((Get-Content -Raw -LiteralPath (Join-Path $snapshot[0].FullName $entry.Key)).Trim() -cne $entry.Value) {
                        throw "The snapshot did not preserve $($entry.Key)."
                    }
                }
            }
            if (!$candidateHash -and (Get-FileHash -LiteralPath $exe).Hash -ne $before) {
                throw "$attempt installed an unexpected executable."
            }
        }
        Assert-Preferences
        if ($PreviousInstaller -and $attempt -eq 'install') { continue }
        if ($candidateHash -and (Get-FileHash -LiteralPath $exe).Hash -ne $candidateHash) {
            throw "$attempt installed an unexpected executable."
        }
        $app = Start-Process -FilePath $exe -ArgumentList '--check-runtime' -WindowStyle Hidden -Wait -PassThru
        if ($app.ExitCode -ne 0) { throw "CompanionIO could not load its runtime after $attempt." }
        if ($attempt -like 'running-app *' -and !$SkipSettingsWebView) {
            $installedVersion = (Get-Item -LiteralPath $exe).VersionInfo.FileVersion
            node (Join-Path $PSScriptRoot 'test-installed-settings.mjs') $exe $installedVersion (Join-Path $test 'WebView')
            if ($LASTEXITCODE -ne 0) { throw "Settings failed after $attempt." }
        }
        if (!(Test-Path -LiteralPath (Join-Path $install 'LICENSE.txt'))) {
            throw 'The installed license notice is missing.'
        }
        $helpers = Get-ChildItem -LiteralPath $install -File -Recurse | Where-Object {
            $_.Extension -in '.py', '.ps1', '.js', '.mjs' -or $_.Name -eq 'python.exe'
        }
        if ($helpers) { throw "Setup installed loose runtime scripts: $($helpers.Name -join ', ')" }
    }
} finally {
    try {
        if ($runningApp -and !$runningApp.HasExited) {
            Stop-Process -Id $runningApp.Id
            $runningApp.WaitForExit()
        }
        if (Test-Path -LiteralPath $uninstaller) {
            $result = Start-Process -FilePath $uninstaller -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
            if ($result.ExitCode -ne 0) { throw "Uninstall failed ($($result.ExitCode))" }
        }
    } finally {
        $env:LOCALAPPDATA = $priorData
    }
}
if (Test-Path -LiteralPath $exe) { throw 'Uninstall left the executable in place.' }
Assert-Preferences
Write-Output "$($attempts -join ', '), and uninstall passed."
