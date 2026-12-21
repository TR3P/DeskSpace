[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$project = 'src/DeskSpace.Win32/DeskSpace.Win32.csproj'
$base = Join-Path $root 'artifacts/aot-experiment'
$publish = Join-Path $base 'publish'
$notices = Join-Path $base 'notices'
$out = Join-Path $base 'distribution'
if (Test-Path $base) { Remove-Item -LiteralPath $base -Recurse -Force }
New-Item -ItemType Directory -Path $publish,$notices,$out -Force | Out-Null

# Build-Portable must run first: identical source, core tests and baseline runtime notices.
$baselineNotices = 'artifacts/portable-win-x64/distribution/DeskSpace-NOTICES.txt'
if (!(Test-Path $baselineNotices)) { throw 'Run Build-Portable.ps1 first.' }
$properties = @('-p:PublishAot=true','-p:PublishReadyToRun=false','-p:PublishSingleFile=false','-p:SelfContained=true','-p:DeskSpaceStartupExperiment=true','-p:TreatWarningsAsErrors=true')
dotnet restore $project -r win-x64 @properties
if ($LASTEXITCODE -ne 0) { throw 'AOT restore failed.' }
$assets = Get-Content -Raw src/DeskSpace.Win32/obj/project.assets.json | ConvertFrom-Json

# Include the runtime notices plus notices of the exact resolved ILCompiler packages.
$parts = @((Get-Content -Raw $baselineNotices))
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
$noticeFile = Join-Path $notices 'DeskSpace-NOTICES.txt'
$parts | Set-Content -LiteralPath $noticeFile -Encoding utf8

dotnet publish $project -c Release -r win-x64 --no-restore @properties -p:DebugType=None -p:DebugSymbols=false "-p:PortableNoticesDirectory=$notices" -o $publish
if ($LASTEXITCODE -ne 0) { throw 'Native AOT publish failed.' }
$exe = Join-Path $publish 'DeskSpace.exe'
if (!(Test-Path $exe -PathType Leaf)) { throw 'Native executable missing.' }
$unexpected = @(Get-ChildItem -LiteralPath $publish -File | Where-Object { $_.Extension -ne '.pdb' -and $_.Name -ne 'DeskSpace.exe' })
if ($unexpected.Count) { throw "Unexpected publish files: $($unexpected.Name -join ', ')" }
$version = ([xml](Get-Content -Raw Directory.Build.props)).Project.PropertyGroup.Version
$info = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
if ($info.ProductName -ne 'Desk Space' -or $info.ProductVersion -ne $version) { throw 'Native executable product metadata does not match Directory.Build.props.' }
Copy-Item -LiteralPath $exe -Destination $out
Copy-Item -LiteralPath $noticeFile -Destination $out
$hash = (Get-FileHash -LiteralPath (Join-Path $out 'DeskSpace.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  DeskSpace.exe" | Set-Content (Join-Path $out 'DeskSpace.exe.sha256') -Encoding ascii
Write-Host "Experimental Native AOT executable: $out/DeskSpace.exe"
