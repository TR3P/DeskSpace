[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PublishDirectory,
    [Parameter(Mandatory)][string]$Version,
    [switch]$RequireSignature
)
$ErrorActionPreference = 'Stop'
$dir = (Resolve-Path -LiteralPath $PublishDirectory).Path
$expected = @('DeskSpace.exe','DeskSpace.dll','DeskSpace.Core.dll','DeskSpace.deps.json','DeskSpace.runtimeconfig.json')
foreach ($name in $expected) {
    if (!(Test-Path -LiteralPath (Join-Path $dir $name) -PathType Leaf)) { throw "Missing $name" }
}
$unexpected = Get-ChildItem -LiteralPath $dir -Force | Where-Object { $_.PSIsContainer -or $_.Name -notin $expected }
if ($unexpected) { throw "Unexpected release contents: $($unexpected.Name -join ', ')" }
foreach ($name in $expected[0..2]) {
    $path = Join-Path $dir $name
    $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($path)
    if ($info.ProductName -ne 'Desk Space' -or $info.ProductVersion -ne $Version) {
        throw "Unexpected product metadata for ${name}: $($info.ProductName) / $($info.ProductVersion)"
    }
    if ($RequireSignature) {
        $signature = Get-AuthenticodeSignature -LiteralPath $path
        if ($signature.Status -ne 'Valid') { throw "Invalid signature on ${name}: $($signature.Status)" }
        Write-Host "$name signed by $($signature.SignerCertificate.Subject)"
    }
}
$config = Get-Content -Raw -LiteralPath (Join-Path $dir 'DeskSpace.runtimeconfig.json') | ConvertFrom-Json
if ($config.runtimeOptions.framework.name -ne 'Microsoft.NETCore.App' -or $config.runtimeOptions.framework.version -notmatch '^10\.') {
    throw 'Expected framework-dependent .NET 10 base runtime.'
}
