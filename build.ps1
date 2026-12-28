[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (!(Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Install Rust from https://rustup.rs, with the Visual Studio C++ build tools.'
}
$target = 'x86_64-pc-windows-msvc'
cargo test --locked --target $target
if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
cargo build --release --locked --target $target
if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
$destination = Join-Path $PSScriptRoot 'artifacts/win-x64'
New-Item -ItemType Directory -Path $destination -Force | Out-Null
Copy-Item "target/$target/release/DeskSpace.exe" $destination -Force
# Draws in memory only. It does not touch the desktop or the saved layout.
$p = Start-Process -FilePath (Join-Path $destination 'DeskSpace.exe') -ArgumentList '--smoke-test' -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "Smoke test failed: $($p.ExitCode)" }
Write-Host "Build complete: $destination/DeskSpace.exe"
