$ErrorActionPreference = 'Stop'

$overlayRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../PoEOverlay')).Path
$overlayExe = Join-Path $overlayRoot 'target/release/poe-overlay.exe'
$legacySettingsExe = Join-Path $overlayRoot 'settings-tauri/target/release/poe-settings.exe'
$webviewMode = '^\s*(?:"[^"]+"|\S+)\s+--(?:settings|live-overlay|quick-regex|currency-strip|loot-filter)(?:\s|$)'
$buildVersion = node (Join-Path $PSScriptRoot 'release.mjs') --build-version
if ($LASTEXITCODE -ne 0 -or -not $buildVersion) { throw 'Could not calculate the overlay build version.' }
Write-Output "Building Overlay $buildVersion."

Add-Type -Namespace OverlayBuild -Name Native -MemberDefinition @'
private delegate bool WindowCallback(IntPtr window, IntPtr state);
[DllImport("user32.dll")]
private static extern bool EnumWindows(WindowCallback callback, IntPtr state);
[DllImport("user32.dll")]
private static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
private static extern int GetWindowText(IntPtr window, System.Text.StringBuilder title, int length);
[DllImport("user32.dll", SetLastError = true)]
private static extern bool PostMessage(IntPtr window, uint message, UIntPtr wparam, IntPtr lparam);

public static bool RequestExit(uint processId) {
    IntPtr tray = IntPtr.Zero;
    EnumWindows((window, state) => {
        uint owner;
        GetWindowThreadProcessId(window, out owner);
        if (owner == processId) {
            var title = new System.Text.StringBuilder(128);
            GetWindowText(window, title, title.Capacity);
            if (title.ToString() == "CompanionIO" || title.ToString() == "PoE2 Overlay") {
                tray = window;
                return false;
            }
        }
        return true;
    }, IntPtr.Zero);
    // Send the same command as the tray's Exit menu item.
    return tray != IntPtr.Zero && PostMessage(tray, 0x0111, new UIntPtr(1), IntPtr.Zero);
}
'@

function Get-WorkspaceProcesses {
    Get-CimInstance Win32_Process -Filter "Name = 'poe-overlay.exe' OR Name = 'poe-settings.exe'" |
        Where-Object {
            $_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -in @(
                [IO.Path]::GetFullPath($overlayExe), [IO.Path]::GetFullPath($legacySettingsExe)
            )
        }
}

function Stop-WorkspaceOverlay($overlay, $settings) {
    if ($overlay) {
        if (-not [OverlayBuild.Native]::RequestExit($overlay.ProcessId)) {
            throw 'Could not close the running overlay through its tray. Close it and retry.'
        }
        $processIds = @($overlay.ProcessId) + @($settings | ForEach-Object ProcessId)
        $deadline = [DateTime]::UtcNow.AddSeconds(15)
        while (Get-Process -Id $processIds -ErrorAction SilentlyContinue) {
            if ([DateTime]::UtcNow -ge $deadline) {
                throw 'The overlay did not shut down cleanly. Close it and retry.'
            }
            Start-Sleep -Milliseconds 150
        }
    }
}

function Start-WorkspaceOverlay {
    $app = Start-Process -FilePath $overlayExe -WorkingDirectory $overlayRoot -WindowStyle Hidden -PassThru
    for ($check = 0; $check -lt 20; $check++) {
        if ($app.HasExited) { throw "The new overlay exited with code $($app.ExitCode)." }
        $webview = Get-WorkspaceProcesses |
            Where-Object ParentProcessId -eq $app.Id |
            Where-Object { $_.CommandLine -match '--live-overlay' }
        if ($webview) {
            Write-Output "Running overlay PID $($app.Id) with Settings WebView PID $($webview.ProcessId)."
            return
        }
        Start-Sleep -Milliseconds 300
    }
    throw "Overlay PID $($app.Id) started, but its Settings WebView did not appear."
}

$processes = @(Get-WorkspaceProcesses)
$overlays = @($processes | Where-Object { $_.Name -eq 'poe-overlay.exe' -and $_.CommandLine -notmatch $webviewMode })
$settings = @($processes | Where-Object { $_.Name -eq 'poe-settings.exe' -or $_.CommandLine -match $webviewMode })
if ($overlays.Count -gt 1 -or ($settings | Where-Object {
    $overlays.Count -ne 1 -or $_.ParentProcessId -ne $overlays[0].ProcessId -or $_.CommandLine -notmatch '--live-overlay'
})) {
    throw 'Close the workspace Settings, Quick Regex, and Loot Filter windows before rebuilding.'
}

$backup = $null
$backupDir = Join-Path $overlayRoot ("target/app-restart-backup-" + [guid]::NewGuid())
try {
    if (Test-Path -LiteralPath $overlayExe) {
        New-Item -ItemType Directory -Path $backupDir -Force | Out-Null
        $backup = Join-Path $backupDir (Split-Path $overlayExe -Leaf)
        Copy-Item -LiteralPath $overlayExe -Destination $backup
    }
    Stop-WorkspaceOverlay $overlays[0] $settings
    $priorTauriConfig = $env:TAURI_CONFIG
    try {
        $tauriConfig = if ($priorTauriConfig) { ConvertFrom-Json -InputObject $priorTauriConfig } else { [pscustomobject]@{} }
        $tauriConfig | Add-Member -NotePropertyName version -NotePropertyValue $buildVersion -Force
        $env:TAURI_CONFIG = $tauriConfig | ConvertTo-Json -Depth 100 -Compress
        cargo build --manifest-path (Join-Path $overlayRoot 'Cargo.toml') --release --locked
        if ($LASTEXITCODE -ne 0) { throw "Release build failed in $overlayRoot." }
        $binaryVersion = (Get-Item -LiteralPath $overlayExe).VersionInfo
        if ($binaryVersion.FileVersion -ne $buildVersion -or $binaryVersion.ProductVersion -ne $buildVersion) {
            throw "Expected Windows binary version $buildVersion, got file $($binaryVersion.FileVersion) and product $($binaryVersion.ProductVersion)."
        }
        Start-WorkspaceOverlay
    } catch {
        $failure = $_
        if ($backup) {
            $current = @(Get-WorkspaceProcesses)
            $currentOverlay = $current | Where-Object { $_.Name -eq 'poe-overlay.exe' -and $_.CommandLine -notmatch $webviewMode } | Select-Object -First 1
            Stop-WorkspaceOverlay $currentOverlay @($current | Where-Object { $_.ParentProcessId -eq $currentOverlay.ProcessId })
            Copy-Item -LiteralPath $backup -Destination $overlayExe -Force
            if ($overlays.Count) {
                Write-Output 'Restoring the previous build.'
                Start-WorkspaceOverlay
            }
        }
        throw $failure
    } finally { $env:TAURI_CONFIG = $priorTauriConfig }
} finally {
    if ($backup) { Remove-Item -LiteralPath $backup -ErrorAction SilentlyContinue }
    if (Test-Path -LiteralPath $backupDir) { Remove-Item -LiteralPath $backupDir -ErrorAction SilentlyContinue }
}
