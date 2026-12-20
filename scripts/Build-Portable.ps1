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
@(
    (Get-Content -Raw LICENSE)
    "`n--- Microsoft .NET Runtime $runtimeVersion license ---`n"
    (Get-Content -Raw (Join-Path $pack 'LICENSE.TXT'))
    "`n--- Microsoft .NET third-party notices ---`n"
    (Get-Content -Raw (Join-Path $pack 'THIRD-PARTY-NOTICES.TXT'))
) | Set-Content -LiteralPath $noticeFile -Encoding utf8
dotnet publish $project -c Release -r win-x64 --self-contained true --no-restore -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:DebugType=None -p:DebugSymbols=false "-p:PortableNoticesDirectory=$notices" -p:TreatWarningsAsErrors=true -o $publish
if ($LASTEXITCODE -ne 0) { throw 'Publish failed.' }
$exe = Join-Path $publish 'DeskSpace.exe'
$files = @(Get-ChildItem -LiteralPath $publish -Force)
if ($files.Count -ne 1 -or !(Test-Path $exe -PathType Leaf)) { throw 'Expected exactly one executable.' }
Copy-Item -LiteralPath $exe -Destination $out
Copy-Item -LiteralPath $noticeFile -Destination $out
$hash = (Get-FileHash -LiteralPath (Join-Path $out 'DeskSpace.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  DeskSpace.exe" | Set-Content (Join-Path $out 'DeskSpace.exe.sha256') -Encoding ascii
Write-Host "Portable executable: $out/DeskSpace.exe"
