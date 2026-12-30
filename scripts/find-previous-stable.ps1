$ErrorActionPreference = 'Stop'

$candidate = (Get-Item 'PoEOverlay/target/dist/CompanionIO.exe').VersionInfo.FileVersion
$candidateCore = [version](($candidate -split '[-+]')[0])
$releases = gh api --paginate --slurp "repos/$env:GITHUB_REPOSITORY/releases?per_page=100"
if ($LASTEXITCODE -ne 0) { throw 'Could not list published releases.' }
$previous = ($releases | ConvertFrom-Json -NoEnumerate) |
  ForEach-Object { $_ } | ForEach-Object { $_ } |
  Where-Object {
    !$_.draft -and !$_.prerelease -and $_.tag_name -match '^v\d+\.\d+\.\d+$' -and
    [version]$_.tag_name.Substring(1) -lt $candidateCore -and
    $_.assets.name -contains 'CompanionIO-Setup.exe'
  } | Sort-Object { [version]$_.tag_name.Substring(1) } -Descending | Select-Object -First 1
if (!$previous) {
  Write-Output "No published Stable installer older than $candidateCore."
  return
}
$downloadDir = 'PoEOverlay/target/previous-stable'
gh release download $previous.tag_name --pattern 'CompanionIO-Setup.exe' --dir $downloadDir
if ($LASTEXITCODE -ne 0) { throw "Could not download $($previous.tag_name)." }
"installer=$downloadDir/CompanionIO-Setup.exe" >> $env:GITHUB_OUTPUT
