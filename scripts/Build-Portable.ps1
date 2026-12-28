[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$target = 'x86_64-pc-windows-msvc'
$out = Join-Path $root 'artifacts/portable-win-x64/distribution'
if (Test-Path $out) { Remove-Item -LiteralPath $out -Recurse -Force }
New-Item -ItemType Directory -Path $out -Force | Out-Null

# Tests, builds and smoke-tests the exact executable that is released.
& (Join-Path $root 'build.ps1')
$exe = Join-Path $out 'DeskSpace.exe'
Copy-Item 'artifacts/win-x64/DeskSpace.exe' $exe

$metadata = cargo metadata --format-version 1 --locked --filter-platform $target | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed.' }
$app = $metadata.packages | Where-Object { $_.name -eq 'deskspace' }
$info = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
if ($info.ProductName -ne 'Desk Space' -or $info.ProductVersion -ne $app.version) {
    throw "Executable metadata ($($info.ProductName) $($info.ProductVersion)) does not match Cargo.toml ($($app.version))."
}

# Collect the license of every package that ends up in the executable, and of Rust itself.
$nodes = @{}
foreach ($node in $metadata.resolve.nodes) { $nodes[$node.id] = $node }
$linked = @{}
$queue = [Collections.Queue]::new()
$queue.Enqueue($app.id)
while ($queue.Count) {
    $id = $queue.Dequeue()
    if ($linked.ContainsKey($id)) { continue }
    $linked[$id] = $true
    foreach ($dep in $nodes[$id].deps) {
        # A null kind is a normal dependency. Build and test dependencies are not in the executable.
        if (@($dep.dep_kinds | Where-Object { $null -eq $_.kind }).Count) { $queue.Enqueue($dep.pkg) }
    }
}
$parts = @((Get-Content -Raw LICENSE))
$sysroot = (rustc --print sysroot).Trim()
$rust = @(Get-ChildItem (Join-Path $sysroot 'share/doc/rust') -Recurse -File -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^(COPYRIGHT|LICENSE-(MIT|APACHE))' })
if (!($rust | Where-Object { $_.Name -match 'LICENSE-MIT' })) { throw "Rust license files not found under $sysroot." }
foreach ($file in $rust) {
    $parts += "`n--- $(rustc --version): $($file.Name) ---`n"
    $parts += Get-Content -Raw -LiteralPath $file.FullName
}
foreach ($package in ($metadata.packages | Where-Object { $linked.ContainsKey($_.id) -and $_.id -ne $app.id } | Sort-Object name, version)) {
    $folder = Split-Path $package.manifest_path
    $files = @(Get-ChildItem -LiteralPath $folder -File | Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE|UNLICENSE)' })
    if (!$files.Count) { throw "No license file in $($package.name) $($package.version)." }
    foreach ($file in $files) {
        $parts += "`n--- $($package.name) $($package.version) ($($package.license)): $($file.Name) ---`n"
        $parts += Get-Content -Raw -LiteralPath $file.FullName
    }
}
$parts | Set-Content -LiteralPath (Join-Path $out 'DeskSpace-NOTICES.txt') -Encoding utf8

$hash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  DeskSpace.exe" | Set-Content (Join-Path $out 'DeskSpace.exe.sha256') -Encoding ascii
Write-Host "Portable executable: $exe"
