[CmdletBinding()]
param(
    [ValidateSet('win-x64','win-arm64')][string]$Runtime = 'win-x64',
    [switch]$SelfContained
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (!(Get-Command dotnet -ErrorAction SilentlyContinue)) {
    throw 'Install the .NET 10 SDK from https://dotnet.microsoft.com/download/dotnet/10.0.'
}
dotnet run --project tests/DeskSpace.Core.Tests -c Release
if ($LASTEXITCODE -ne 0) { throw 'Layout tests failed.' }
$mode = if ($SelfContained) { 'self-contained' } else { 'framework-dependent' }
$destination = Join-Path $PSScriptRoot "artifacts/$Runtime-$mode"
$sc = if ($SelfContained) { 'true' } else { 'false' }
$project = 'src/DeskSpace.Win32/DeskSpace.Win32.csproj'
if (Test-Path $destination) { Remove-Item -LiteralPath $destination -Recurse -Force }
dotnet publish $project -c Release -r $Runtime --self-contained $sc -o $destination -p:DebugType=None
if ($LASTEXITCODE -ne 0) { throw 'Publish failed.' }
Write-Host "Build complete: $destination/DeskSpace.exe"
