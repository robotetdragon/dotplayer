# Construit dist\DotPlayer-<version>.msi : compile, prépare, signe et empaquette.
#
# Outils attendus dans $env:USERPROFILE\.dotplayer-build (voir docs/compilation-et-installation.md) :
#   dotnet\        SDK .NET 8 (pour WiX)        wix\       WiX 5 (dotnet tool) + WixToolset.Util.wixext
#   sdk\           NuGet Microsoft.Windows.SDK.BuildTools (makeappx, signtool)
#   signing\       dotplayer.pfx, dotplayer.cer, password.txt (certificat CN=DotPlayer)
# Rust (GNU) et MinGW (WinLibs) comme pour une compilation normale.

param([switch]$NoBuild)
# 'Continue' : sous PowerShell 5.1, la sortie d'erreur des outils natifs (cargo écrit sa
# progression sur stderr) deviendrait une erreur fatale ; on teste $LASTEXITCODE à la place.
$ErrorActionPreference = 'Continue'
$proj  = Split-Path $PSScriptRoot -Parent
$tools = Join-Path $env:USERPROFILE '.dotplayer-build'
$sign  = Join-Path $tools 'signing'

function Find-Tool($name) {
    $t = Get-ChildItem (Join-Path $tools 'sdk') -Recurse -Filter $name | Where-Object FullName -match '\\x64\\' | Select-Object -First 1
    if (-not $t) { throw "$name introuvable dans $tools\sdk" }
    $t.FullName
}
$makeappx = Find-Tool 'makeappx.exe'
$signtool = Find-Tool 'signtool.exe'
$wix = Join-Path $tools 'wix\wix.exe'
$env:DOTNET_ROOT = Join-Path $tools 'dotnet'
$env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
$env:DOTNET_NOLOGO = '1'

# dossier de sortie de cargo (lu dans .cargo/config.toml, sinon target\)
$target = Join-Path $proj 'target'
$cfg = Join-Path $proj '.cargo\config.toml'
if (Test-Path $cfg) {
    $m = Select-String -Path $cfg -Pattern 'target-dir\s*=\s*"([^"]+)"' | Select-Object -First 1
    if ($m) { $target = $m.Matches[0].Groups[1].Value }
}
$release = Join-Path $target 'release'
$version = (Select-String -Path (Join-Path $proj 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value

if (-not $NoBuild) {
    $mg = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Directory -ErrorAction SilentlyContinue |
        Where-Object Name -match WinLibs | ForEach-Object { Get-ChildItem $_.FullName -Recurse -Filter dlltool.exe | Select-Object -First 1 } |
        Select-Object -First 1
    if ($mg) { $env:PATH = "$($mg.DirectoryName);$env:PATH" }
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
    Push-Location $proj; cargo build --release; if ($LASTEXITCODE) { throw 'échec cargo (dotplayer)' }; Pop-Location
    Push-Location (Join-Path $proj 'shellext'); cargo build --release; if ($LASTEXITCODE) { throw 'échec cargo (shellext)' }; Pop-Location
}

# 1. préparation
$stage = Join-Path $target 'msi-stage'
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory $stage | Out-Null
Copy-Item (Join-Path $release 'dotplayer.exe'), (Join-Path $release 'dotplayer_shell.dll') $stage
# appli fenêtrée : PowerShell n'attendrait pas sa fin sans Start-Process -Wait
$p = Start-Process (Join-Path $stage 'dotplayer.exe') -ArgumentList '--package-assets', "`"$stage`"" -Wait -PassThru
if ($p.ExitCode) { throw 'échec --package-assets' }
Copy-Item (Join-Path $sign 'dotplayer.cer') $stage

# 2. signature de l'exe et de la DLL, puis paquets .msix signés (paquets « sparse » : /nv)
$pfx = Join-Path $sign 'dotplayer.pfx'
$pw = Get-Content (Join-Path $sign 'password.txt') -Raw
function Sign($file) {
    & $signtool sign /q /fd SHA256 /f $pfx /p $pw $file
    if ($LASTEXITCODE) { throw "échec signature : $file" }
}
Sign (Join-Path $stage 'dotplayer.exe')
Sign (Join-Path $stage 'dotplayer_shell.dll')
foreach ($p in 'pkg-play', 'pkg-queue') {
    $out = Join-Path $stage "$p.msix"
    & $makeappx pack /o /nv /d (Join-Path $stage $p) /p $out | Out-Null
    if ($LASTEXITCODE) { throw "échec makeappx : $p" }
    Sign $out
}

# 3. MSI
$thumb = (New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 (Join-Path $sign 'dotplayer.cer')).Thumbprint
$dist = Join-Path $proj 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
$msi = Join-Path $dist "DotPlayer-$version.msi"
& $wix build (Join-Path $PSScriptRoot 'dotplayer.wxs') -arch x64 -ext WixToolset.Util.wixext `
    -d "Version=$version" -d "Stage=$stage" -d "CertThumbprint=$thumb" -o $msi
if ($LASTEXITCODE) { throw 'échec wix build' }
Sign $msi
Remove-Item (Join-Path $dist "DotPlayer-$version.wixpdb") -ErrorAction SilentlyContinue
Write-Host "MSI : $msi ($([math]::Round((Get-Item $msi).Length / 1MB, 1)) Mo)"
