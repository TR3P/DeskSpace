[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$project = 'tools/DeskSpace.FontProbe/DeskSpace.FontProbe.csproj'
$base = Join-Path $root 'artifacts/font-probe'
$publish = Join-Path $base 'publish'
$out = Join-Path $base 'distribution'
if (Test-Path $base) { Remove-Item -LiteralPath $base -Recurse -Force }
New-Item -ItemType Directory -Path $publish,$out -Force | Out-Null
$notices = Join-Path $root 'artifacts/aot-experiment/notices'
$noticeFile = Join-Path $notices 'DeskSpace-NOTICES.txt'
if (!(Test-Path $noticeFile)) { throw 'Run Build-Portable.ps1 and Build-AotExperiment.ps1 first.' }
$properties = @('-p:PublishAot=true','-p:SelfContained=true','-p:PublishReadyToRun=false','-p:TreatWarningsAsErrors=true')
dotnet restore $project -r win-x64 @properties
if ($LASTEXITCODE -ne 0) { throw 'Font probe restore failed.' }

# Reuse the already assembled runtime/ILCompiler notices only if the exact probe runtime
# and compiler package identities match the earlier DeskSpace AOT restore.
function Get-RuntimePacks($assets) {
    $pattern = '^(Microsoft\.NETCore\.App\.Runtime\.win-x64|(?:runtime\.win-x64\.)?Microsoft\.DotNet\.ILCompiler)$'
    foreach ($entry in $assets.libraries.PSObject.Properties) {
        $parts = $entry.Name.Split('/')
        if ($parts[0] -match $pattern) { $entry.Name.ToLowerInvariant() }
    }
    foreach ($framework in $assets.project.frameworks.PSObject.Properties) {
        foreach ($dependency in @($framework.Value.downloadDependencies)) {
            if ($dependency.name -match $pattern) {
                if ($dependency.version -notmatch '^\[([^,]+),\s*([^\]]+)\]$' -or $Matches[1] -ne $Matches[2]) { throw "Non-exact version: $($dependency.name)" }
                "$($dependency.name)/$($Matches[1])".ToLowerInvariant()
            }
        }
    }
}
$reference = Get-Content -Raw src/DeskSpace.Win32/obj/project.assets.json | ConvertFrom-Json
$probe = Get-Content -Raw tools/DeskSpace.FontProbe/obj/project.assets.json | ConvertFrom-Json
$referencePacks = @(Get-RuntimePacks $reference | Sort-Object -Unique)
$probePacks = @(Get-RuntimePacks $probe | Sort-Object -Unique)
if (!($probePacks | Where-Object { $_ -match 'ilcompiler/' })) { throw 'Cannot establish probe ILCompiler package version.' }
foreach ($pack in $probePacks) {
    if ($pack -notin $referencePacks) { throw "No matching audited runtime notices for $pack" }
}

dotnet publish $project -c Release -r win-x64 --self-contained true --no-restore @properties -p:DebugType=None -p:DebugSymbols=false "-p:PortableNoticesDirectory=$notices" -o $publish
if ($LASTEXITCODE -ne 0) { throw 'Font probe publish failed.' }
$exe = Join-Path $publish 'DeskSpace.FontProbe.exe'
if (!(Test-Path $exe -PathType Leaf)) { throw 'Font probe executable missing.' }
$extra = @(Get-ChildItem -LiteralPath $publish -File | Where-Object { $_.Extension -ne '.pdb' -and $_.Name -ne 'DeskSpace.FontProbe.exe' })
if ($extra.Count) { throw "Unexpected probe output files: $($extra.Name -join ', ')" }
& $exe --smoke
if ($LASTEXITCODE -ne 0) { throw 'Font probe runtime smoke test failed.' }
Copy-Item -LiteralPath $exe -Destination $out
Copy-Item -LiteralPath $noticeFile -Destination $out
Copy-Item -LiteralPath (Join-Path $root 'tools/DeskSpace.FontProbe/README.md') -Destination $out
$hash = (Get-FileHash -LiteralPath (Join-Path $out 'DeskSpace.FontProbe.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  DeskSpace.FontProbe.exe" | Set-Content (Join-Path $out 'DeskSpace.FontProbe.exe.sha256') -Encoding ascii
Write-Host "Experimental font probe: $out/DeskSpace.FontProbe.exe"
