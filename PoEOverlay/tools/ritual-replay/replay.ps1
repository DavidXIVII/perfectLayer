[CmdletBinding(DefaultParameterSetName = 'Replay')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Replay')]
    [string]$Frame,
    [Parameter(ParameterSetName = 'Replay')]
    [string]$Expected = '-',
    [Parameter(ParameterSetName = 'Replay')]
    [Parameter(Mandatory, ParameterSetName = 'FixtureDraft')]
    [string]$League = '-',
    [Parameter(ParameterSetName = 'Replay')]
    [string]$Focus = '-',
    [Parameter(ParameterSetName = 'Replay')]
    [ValidatePattern('^\d+,\d+$')][string]$CropOrigin,
    [Parameter(ParameterSetName = 'Replay')]
    [ValidateSet('baseline', 'challenger', 'both')][string]$Mode = 'baseline',
    [Parameter(Mandatory, ParameterSetName = 'FixtureDraft')]
    [string]$FixtureFrom
)
$ErrorActionPreference = 'Stop'
if ($PSCmdlet.ParameterSetName -eq 'FixtureDraft') {
    $ids = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $rows = @(foreach ($line in Get-Content -Encoding UTF8 -LiteralPath $FixtureFrom) {
        $fields = $line -split '\t'
        if ($fields[0] -cne $League) { continue }
        if ($fields.Count -notin 8, 9 -or !$fields[1] -or !$fields[2] -or
            $fields[3] -notmatch '^[1-4]$' -or $fields[4] -notmatch '^[1-4]$' -or
            $fields[7] -notmatch '^[0-9a-f]{864}$' -or ($fields.Count -eq 9 -and $fields[8] -cnotin '', 'stack')) {
            throw "Invalid artwork catalog row for $League."
        }
        $isStack = $fields[8] -ceq 'stack'
        if ($isStack -and !$fields[1].StartsWith('Omen of ', [StringComparison]::Ordinal)) { continue }
        if (!$ids.Add($fields[2])) { throw "Duplicate fixture identity: $($fields[2])." }
        $entry = $fields[1..4] + @('1', '1', $fields[7])
        if ($isStack) { $entry += 'stack' }
        $entry -join "`t"
    })
    if (!$rows.Count) { throw "No fixture rows found for $League." }
    $target = (New-Item -ItemType Directory -Force (Join-Path $PSScriptRoot '../../target')).FullName
    $draft = Join-Path $target 'ritual-icon-catalog.candidate.tsv'
    [IO.File]::WriteAllLines($draft, [string[]]$rows, [Text.UTF8Encoding]::new($false))
    $omens = @($rows | Where-Object { $_ -clike 'Omen of *' }).Count
    Write-Output "Wrote $($rows.Count) icons ($omens Omens) to $draft"
    exit 0
}
$framePath = (Resolve-Path -LiteralPath $Frame).Path
if ($Expected -ne '-') {
    $Expected = (Resolve-Path -LiteralPath $Expected).Path
}
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    $binary = & (Join-Path $PSScriptRoot 'build.ps1')

    if ([IO.Path]::GetExtension($framePath) -eq '.raw' -and $CropOrigin) {
        throw 'CropOrigin requires an image file'
    }
    $width = 2560
    $height = 1440
    if ([IO.Path]::GetExtension($framePath) -ne '.raw') {
        Add-Type -AssemblyName System.Drawing
        $bitmap = [Drawing.Bitmap]::new($framePath)
        try {
            if ($CropOrigin) {
                $left, $top = $CropOrigin.Split(',') | ForEach-Object { [int]$_ }
                if ($left + $bitmap.Width -gt 2560 -or $top + $bitmap.Height -gt 1440) {
                    throw 'Cropped capture does not fit in a 2560x1440 frame at CropOrigin'
                }
                $source = $bitmap
                $bitmap = [Drawing.Bitmap]::new(2560, 1440)
                $graphics = [Drawing.Graphics]::FromImage($bitmap)
                try { $graphics.DrawImageUnscaled($source, $left, $top) }
                finally {
                    $graphics.Dispose()
                    $source.Dispose()
                }
            }
            $width = $bitmap.Width
            $height = $bitmap.Height
            $rectangle = [Drawing.Rectangle]::new(0, 0, $width, $height)
            $data = $bitmap.LockBits($rectangle, 'ReadOnly', 'Format32bppArgb')
            try {
                $bytes = [byte[]]::new($width * $height * 4)
                for ($row = 0; $row -lt $height; $row++) {
                    $source = [IntPtr]::Add($data.Scan0, $row * $data.Stride)
                    [Runtime.InteropServices.Marshal]::Copy($source, $bytes, $row * $width * 4, $width * 4)
                }
                $tempFrame = Join-Path (Resolve-Path target).Path ("replay-$PID.raw")
                [IO.File]::WriteAllBytes($tempFrame, $bytes)
                $framePath = $tempFrame
            } finally { $bitmap.UnlockBits($data) }
        } finally { $bitmap.Dispose() }
    }

    $replayArgs = @($framePath, $League, $Expected, $Focus, $width, $height, $Mode)
    & $binary @replayArgs
    $result = $LASTEXITCODE
} finally {
    if ($tempFrame) { Remove-Item -LiteralPath $tempFrame -ErrorAction SilentlyContinue }
    Pop-Location
}
exit $result
