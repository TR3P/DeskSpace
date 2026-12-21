[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$project = 'src/DeskSpace.Win32/DeskSpace.Win32.csproj'
$base = Join-Path $root 'artifacts/portable-win-x64'
$publish = Join-Path $base 'publish'
$notices = Join-Path $base 'notices'
$out = Join-Path $base 'distribution'
if (Test-Path $base) { Remove-Item -LiteralPath $base -Recurse -Force }
New-Item -ItemType Directory -Path $publish,$notices,$out -Force | Out-Null
dotnet run --project tests/DeskSpace.Core.Tests -c Release
if ($LASTEXITCODE -ne 0) { throw 'Core tests failed.' }
dotnet restore $project -r win-x64 -p:SelfContained=true -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:TreatWarningsAsErrors=true
if ($LASTEXITCODE -ne 0) { throw 'Restore failed.' }
$assets = Get-Content -Raw src/DeskSpace.Win32/obj/project.assets.json | ConvertFrom-Json
$deps = @($assets.project.frameworks.PSObject.Properties | ForEach-Object { $_.Value.downloadDependencies } | Where-Object { $_.name -eq 'Microsoft.NETCore.App.Runtime.win-x64' })
if ($deps.Count -ne 1 -or $deps[0].version -notmatch '^\[([^,]+),\s*([^\]]+)\]$' -or $Matches[1] -ne $Matches[2]) { throw 'Cannot determine exact bundled runtime version.' }
$runtimeVersion = $Matches[1]
$pack = $null
foreach ($folder in $assets.packageFolders.PSObject.Properties.Name) {
    $candidate = Join-Path $folder "microsoft.netcore.app.runtime.win-x64/$runtimeVersion"
    if (Test-Path $candidate) { $pack = $candidate; break }
}
if (!$pack) { throw 'Runtime licensing package not found.' }
$noticeFile = Join-Path $notices 'DeskSpace-NOTICES.txt'
$parts = @(
    (Get-Content -Raw LICENSE)
    "`n--- Microsoft .NET Runtime $runtimeVersion license ---`n"
    (Get-Content -Raw (Join-Path $pack 'LICENSE.TXT'))
    "`n--- Microsoft .NET third-party notices ---`n"
    (Get-Content -Raw (Join-Path $pack 'THIRD-PARTY-NOTICES.TXT'))
)

# Resolve the exact Native AOT toolchain after collecting the runtime license and notices.
$properties = @('-p:PublishAot=true','-p:PublishReadyToRun=false','-p:PublishSingleFile=false','-p:SelfContained=true','-p:TreatWarningsAsErrors=true')
dotnet restore $project -r win-x64 @properties
if ($LASTEXITCODE -ne 0) { throw 'AOT restore failed.' }
$assets = Get-Content -Raw src/DeskSpace.Win32/obj/project.assets.json | ConvertFrom-Json

# Include the runtime notices plus notices of the exact resolved ILCompiler packages.
$packages = @()
foreach ($entry in $assets.libraries.PSObject.Properties) {
    if ($entry.Name -match '^((?:runtime\.win-x64\.)?Microsoft\.DotNet\.ILCompiler)/(.+)$') {
        $packages += [pscustomobject]@{ name = $Matches[1]; version = $Matches[2] }
    }
}
foreach ($framework in $assets.project.frameworks.PSObject.Properties) {
    foreach ($dependency in @($framework.Value.downloadDependencies)) {
        if ($dependency.name -match '^(?:runtime\.win-x64\.)?Microsoft\.DotNet\.ILCompiler$') {
            if ($dependency.version -notmatch '^\[([^,]+),\s*([^\]]+)\]$' -or $Matches[1] -ne $Matches[2]) {
                throw "Cannot determine exact version for $($dependency.name)."
            }
            $packages += [pscustomobject]@{ name = $dependency.name; version = $Matches[1] }
        }
    }
}
$packages = @($packages | Sort-Object name,version -Unique)
if (!$packages.Count) { throw 'No resolved ILCompiler packages found.' }
foreach ($package in $packages) {
    $pack = $null
    foreach ($folder in $assets.packageFolders.PSObject.Properties.Name) {
        $candidate = Join-Path $folder "$($package.name.ToLowerInvariant())/$($package.version)"
        if (Test-Path $candidate) { $pack = $candidate; break }
    }
    if (!$pack) { throw "Missing exact ILCompiler package: $($package.name) $($package.version)" }
    foreach ($file in @(Get-ChildItem -LiteralPath $pack -File | Where-Object { $_.Name -match '^(LICENSE|THIRD[-_ ]PARTY[-_ ]NOTICES|NOTICE)(\..+)?$' })) {
        $parts += "`n--- $($package.name) $($package.version): $($file.Name) ---`n"
        $parts += Get-Content -Raw -LiteralPath $file.FullName
    }
}
$parts | Set-Content -LiteralPath $noticeFile -Encoding utf8

dotnet publish $project -c Release -r win-x64 --no-restore @properties -p:DebugType=None -p:DebugSymbols=false "-p:PortableNoticesDirectory=$notices" -o $publish
if ($LASTEXITCODE -ne 0) { throw 'Native AOT publish failed.' }
$exe = Join-Path $publish 'DeskSpace.exe'
if (!(Test-Path $exe -PathType Leaf)) { throw 'Native executable missing.' }
$unexpected = @(Get-ChildItem -LiteralPath $publish -File | Where-Object { $_.Extension -ne '.pdb' -and $_.Name -ne 'DeskSpace.exe' })
if ($unexpected.Count) { throw "Unexpected publish files: $($unexpected.Name -join ', ')" }
if (@(Get-ChildItem -LiteralPath $publish -Directory).Count) { throw 'Unexpected publish subdirectory.' }
$version = ([xml](Get-Content -Raw Directory.Build.props)).Project.PropertyGroup.Version
$info = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
if ($info.ProductName -ne 'Desk Space' -or $info.ProductVersion -ne $version) { throw 'Native executable product metadata does not match Directory.Build.props.' }
# Exercise the exact production executable in memory; no desktop/settings changes.
$p = Start-Process -FilePath $exe -ArgumentList '--text-renderer-smoke' -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "Native AOT text renderer smoke test failed: $($p.ExitCode)" }
Write-Host 'Native AOT text renderer smoke passed at 100%, 125%, 150%, and 200% scales.'
Copy-Item -LiteralPath $exe -Destination $out
Copy-Item -LiteralPath $noticeFile -Destination $out
$hash = (Get-FileHash -LiteralPath (Join-Path $out 'DeskSpace.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  DeskSpace.exe" | Set-Content (Join-Path $out 'DeskSpace.exe.sha256') -Encoding ascii
Write-Host "Native AOT portable executable: $out/DeskSpace.exe"
