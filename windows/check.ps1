$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
cargo test --locked --lib
if ($LASTEXITCODE) { throw 'Windows Rust checks failed.' }
dotnet run --project windows/tests/Checks.csproj
if ($LASTEXITCODE) { throw 'Windows service controller checks failed.' }
& ./setup.ps1 -CheckOnly
foreach ($screen in 'settings','connection','languages','stopped','review','activity','toolbar','title','folders','episodes','priority','missing','seasons') {
    if ((Get-Item "build/proof/$screen.png").Length -lt 1024) { throw "Missing $screen proof." }
}

$icon = [IO.File]::ReadAllBytes((Resolve-Path 'windows\obj\BeerVolcano.ico').Path)
$sizes = @(16,20,24,32,40,48,64,96,128,256)
if ([BitConverter]::ToUInt16($icon,4) -ne $sizes.Length) { throw 'Missing Windows icon sizes.' }
for ($i=0; $i -lt $sizes.Length; ++$i) {
    $entry = 6 + 16 * $i
    $offset = [BitConverter]::ToUInt32($icon,$entry+12)
    if ($icon[$offset] -ne 137 -or $icon[$entry] -ne ($sizes[$i] % 256) -or
        ($icon[$offset+18]*256 + $icon[$offset+19]) -ne $sizes[$i]) {
        throw "Missing Windows icon at $($sizes[$i]) pixels."
    }
}
Write-Host 'PASS Windows icon includes ten native sizes.'
