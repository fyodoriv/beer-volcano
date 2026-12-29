$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
cargo test --locked --lib
if ($LASTEXITCODE) { throw 'Windows Rust checks failed.' }
dotnet run --project windows/tests/Checks.csproj
if ($LASTEXITCODE) { throw 'Windows service controller checks failed.' }
& ./setup.ps1 -CheckOnly
foreach ($screen in 'settings','connection','languages','stopped','review','activity','toolbar') {
    if ((Get-Item "build/proof/$screen.png").Length -lt 1024) { throw "Missing $screen proof." }
}
