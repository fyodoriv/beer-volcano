# Run from a trusted checkout. Build and test in a staging folder before replacing an installation.
[CmdletBinding()]
param([switch]$CheckOnly)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw 'Use an x64 shell on Windows 11.'
}
Set-Location $PSScriptRoot
$env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
foreach ($tool in 'dotnet','cargo') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Missing $tool. See INSTALL.md." }
}
if (-not (dotnet --list-sdks | Select-String '^10\.')) { throw 'Install the .NET 10 x64 SDK.' }
if (-not $CheckOnly) {
    $docker = 'C:\Program Files\Docker\Docker\resources\bin\docker.exe'
    if (-not (Test-Path $docker)) { throw 'Install Docker Desktop for all users with Linux containers.' }
    $env:DOCKER_HOST = 'npipe:////./pipe/dockerDesktopLinuxEngine'
    Remove-Item Env:DOCKER_CONTEXT -ErrorAction SilentlyContinue
    if ((& $docker info --format '{{.OSType}}') -ne 'linux') { throw 'Start Docker Desktop in Linux mode.' }
    if (Get-Process -Name BeerVolcano -ErrorAction SilentlyContinue) {
        throw 'Stop the media apps and quit Beer Volcano from the tray before updating.'
    }
}
$homeDir = Join-Path $env:LOCALAPPDATA 'Beer Volcano'
if ($CheckOnly) { $homeDir = Join-Path $PSScriptRoot 'build\Windows' }
$stage = Join-Path $homeDir ('stage-' + [Guid]::NewGuid().ToString('N'))
$target = Join-Path $homeDir 'App'
$project = 'windows\BeerVolcano.csproj'
New-Item -ItemType Directory -Path $stage -Force | Out-Null
New-Item -ItemType Directory -Path 'windows\obj' -Force | Out-Null

# Reuse the one artwork source and the same language catalog as the Mac picker.
Add-Type -AssemblyName System.Drawing
$source = [Drawing.Bitmap]::FromFile((Resolve-Path 'art\BeerVolcano.png').Path)
# Include native sizes for the tray, taskbar, shortcuts and high-DPI displays.
$sizes = @(16,20,24,32,40,48,64,96,128,256)
$iconPath = Join-Path $PSScriptRoot 'windows\obj\BeerVolcano.ico'
$writer = [IO.BinaryWriter]::new([IO.File]::Create($iconPath))
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Length)
    $offset = 6 + 16 * $sizes.Length
    foreach ($size in $sizes) {
        $bitmap = [Drawing.Bitmap]::new($size,$size)
        $canvas = [Drawing.Graphics]::FromImage($bitmap)
        $png = [IO.MemoryStream]::new()
        try {
            $canvas.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $canvas.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $canvas.DrawImage($source,0,0,$size,$size)
            $bitmap.Save($png,[Drawing.Imaging.ImageFormat]::Png)
            $writer.Write([byte]($size % 256))
            $writer.Write([byte]($size % 256))
            $writer.Write([uint16]0)
            $writer.Write([uint16]1)
            $writer.Write([uint16]32)
            $writer.Write([uint32]$png.Length)
            $writer.Write([uint32]$offset)
            $entry = $writer.BaseStream.Position
            $writer.BaseStream.Position = $offset
            $writer.Write($png.ToArray())
            $offset += $png.Length
            $writer.BaseStream.Position = $entry
        } finally { $png.Dispose(); $canvas.Dispose(); $bitmap.Dispose() }
    }
} finally { $writer.Dispose(); $source.Dispose() }
$catalog = @{}
$text = Get-Content -LiteralPath 'app\Session.swift' -Raw
$block = [regex]::Match($text, 'static let names=\[([^\]]+)\]').Groups[1].Value
foreach ($pair in [regex]::Matches($block, '"([a-z]{2})":"([A-Za-z ]+)"')) {
    $catalog.Add($pair.Groups[1].Value, $pair.Groups[2].Value)
}
if ($catalog.Count -lt 40 -or $catalog['en'] -ne 'English') { throw 'Check the language catalog.' }
[IO.File]::WriteAllText((Join-Path $stage 'languages.json'), ($catalog | ConvertTo-Json -Compress))

cargo build --release --locked --target-dir target --bin bv-core
if ($LASTEXITCODE) { throw 'Install the Rust MSVC toolchain and C++ build tools. See INSTALL.md.' }
Copy-Item 'target\release\bv-core.exe' $stage
dotnet restore $project --locked-mode
if ($LASTEXITCODE) { throw 'Could not restore the locked WebView2 SDK.' }
dotnet publish $project --no-restore -c Release -o $stage
if ($LASTEXITCODE) { throw 'Windows build failed.' }
foreach ($file in 'WebView2Loader.dll','BeerVolcano.exe','bv-core.exe','Dockerfile','ui\resources\PlexTitle.js','ui\resources\Requests.html','ui\resources\Guide.html','ui\art\BeerVolcano.png','LICENSE','NOTICE.md') {
    if (-not (Test-Path (Join-Path $stage $file))) { throw "Missing $file" }
}
$proof = Join-Path $stage 'proof'
New-Item -ItemType Directory -Path $proof | Out-Null
$test = Start-Process -WorkingDirectory $stage -FilePath (Join-Path $stage 'BeerVolcano.exe') -ArgumentList '--check-ui' -PassThru -NoNewWindow
if (-not $test.WaitForExit(90000)) { $test.Kill(); throw 'Windows self-check timed out.' }
if ($test.ExitCode -ne 0) { throw 'Windows self-check failed. Check Microsoft Edge WebView2 Runtime.' }
# Match Mac setup. Keep existing skills and commands, including other installations.
function Add-BeerVolcanoShortcuts([string]$ProfileRoot) {
    $sourceSkill = Join-Path $PSScriptRoot 'skills\beer-volcano'
    foreach ($agent in '.agents','.claude') {
        $parent = Join-Path $ProfileRoot $agent
        $skills = Join-Path $parent 'skills'
        $linkPath = Join-Path $skills 'beer-volcano'
        if ((Test-Path -LiteralPath $linkPath) -or (Test-Path -LiteralPath (Join-Path $parent 'commands\beer-volcano.md'))) {
            Write-Output "Kept the existing $agent shortcut."
            continue
        }
        New-Item -ItemType Directory -Path $skills -Force | Out-Null
        New-Item -ItemType Junction -Path $linkPath -Target $sourceSkill | Out-Null
    }
}
if ($CheckOnly) {
    $fixture = Join-Path $stage 'test-profile'
    $commands = Join-Path $fixture '.claude\commands'
    New-Item -ItemType Directory -Path $commands -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $commands 'beer-volcano.md') -Value 'keep'
    Add-BeerVolcanoShortcuts $fixture
    Add-BeerVolcanoShortcuts $fixture
    $shortcut = Join-Path $fixture '.agents\skills\beer-volcano'
    if (-not (Test-Path -LiteralPath (Join-Path $shortcut 'SKILL.md')) -or
        (Test-Path -LiteralPath (Join-Path $fixture '.claude\skills\beer-volcano')) -or
        (Get-Content -LiteralPath (Join-Path $commands 'beer-volcano.md')) -ne 'keep') { throw 'Agent shortcut check failed.' }
    [IO.Directory]::Delete($shortcut)
    Write-Output 'PASS agent shortcut and existing command preservation'
    Move-Item -LiteralPath $proof -Destination (Join-Path $PSScriptRoot 'build\proof')
    Write-Output 'PASS staged Windows installation'
    return
}
Remove-Item -LiteralPath $proof -Recurse -Force

$backup = Join-Path $homeDir ('previous-' + [Guid]::NewGuid().ToString('N'))
if (Test-Path $target) {
    if (-not (Test-Path (Join-Path $target 'BeerVolcano.exe'))) { throw 'Unexpected app directory. Check the existing installation.' }
    Move-Item -LiteralPath $target -Destination $backup
}
try { Move-Item -LiteralPath $stage -Destination $target }
catch {
    if (Test-Path $backup) { Move-Item -LiteralPath $backup -Destination $target }
    throw
}
$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Beer Volcano.lnk'))
$link.TargetPath = Join-Path $target 'BeerVolcano.exe'
$link.WorkingDirectory = $target
$link.Save()
if (Test-Path $backup) { Remove-Item -LiteralPath $backup -Force -Recurse }
try { Add-BeerVolcanoShortcuts $env:USERPROFILE }
catch { Write-Warning 'Could not add all agent shortcuts. Ask your agent to use the skill in the source folder.' }
Start-Process -FilePath $link.TargetPath
Write-Output 'Open Beer Volcano from Start. Choose a connection and languages. Setup leaves transfers off.'
