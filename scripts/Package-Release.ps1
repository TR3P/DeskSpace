[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PublishDirectory,
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '../artifacts/release'),
    [switch]$Signed
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$version = ([xml](Get-Content -Raw (Join-Path $root 'Directory.Build.props'))).Project.PropertyGroup.Version
& (Join-Path $PSScriptRoot 'Test-ReleaseBinaries.ps1') -PublishDirectory $PublishDirectory -Version $version -RequireSignature:$Signed
$dir = (Resolve-Path -LiteralPath $PublishDirectory).Path
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$out = (Resolve-Path -LiteralPath $OutputDirectory).Path
$status = if ($Signed) { 'signed' } else { 'unsigned' }
$name = "DeskSpace-v$version-win-x64-framework-dependent-$status.zip"
$zip = Join-Path $out $name
$checksum = "$zip.sha256"
if ((Test-Path $zip) -or (Test-Path $checksum)) { throw 'Release output already exists; choose a clean output folder.' }
$temp = Join-Path ([IO.Path]::GetTempPath()) ("DeskSpace-package-" + [guid]::NewGuid())
try {
    $stage = New-Item -ItemType Directory -Path (Join-Path $temp 'DeskSpace') -Force
    Get-ChildItem -LiteralPath $dir | Copy-Item -Destination $stage.FullName -Recurse
    foreach ($file in @('LICENSE','PRIVACY.md','THIRD-PARTY-NOTICES.md')) {
        Copy-Item -LiteralPath (Join-Path $root $file) -Destination $stage.FullName
    }
    @"
Desk Space $version (Windows x64, $status)
Requires Microsoft .NET 10 Runtime (base runtime, x64):
https://dotnet.microsoft.com/download/dotnet/10.0
Extract every file into a permanent folder and run DeskSpace.exe.
No administrator access is required for normal operation.
Exit Desk Space before upgrading; disable Start with Windows before removing it.
Verify the ZIP SHA-256 and download only from the project's official release.
"@ | Set-Content -LiteralPath (Join-Path $stage.FullName 'READ ME FIRST.txt') -Encoding utf8
    Compress-Archive -LiteralPath $stage.FullName -DestinationPath $zip -CompressionLevel Optimal
    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $name" | Set-Content -LiteralPath $checksum -Encoding ascii
    Write-Host "Created $zip"
} finally {
    if (Test-Path $temp) { Remove-Item -LiteralPath $temp -Recurse -Force }
}
