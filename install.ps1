# Installe Oto Player dans %LOCALAPPDATA%\Programs\DotPlayer (NTFS : Windows refuse
# d'enregistrer un paquet sur un disque exFAT comme D:), installe les menus clic
# droit (classique + Windows 11) et relance le lecteur.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$rel = 'C:\Users\chris\.cargo\targets\dotplayer\release'
$dest = Join-Path $env:LOCALAPPDATA 'Programs\DotPlayer'

Get-Process dotplayer -ErrorAction SilentlyContinue | Stop-Process
Start-Sleep -Milliseconds 800
Get-AppxPackage 'DotPlayer.ShellExt*' | Remove-AppxPackage
# la DLL du menu est chargée par un dllhost tant que l'Explorateur l'utilise
Get-Process dllhost -ErrorAction SilentlyContinue | Where-Object {
    try { $_.Modules.FileName -like '*dotplayer_shell.dll' } catch { $false }
} | Stop-Process -Force
Start-Sleep -Milliseconds 300
New-Item -ItemType Directory -Force $dest | Out-Null
New-Item -ItemType Directory -Force dist | Out-Null
foreach ($f in 'dotplayer.exe', 'dotplayer_shell.dll') {
    Copy-Item "$rel\$f" dist\ -Force
    Copy-Item "$rel\$f" $dest -Force
}

Start-Process -Wait "$dest\dotplayer.exe" -ArgumentList '--register'

$pkg = @(Get-AppxPackage 'DotPlayer.ShellExt*')
if ($pkg.Count -eq 2) {
    Write-Host "Menu Windows 11 : OK ($($pkg.Name -join ', '))" -ForegroundColor Green
} else {
    Write-Host 'Menu Windows 11 : échec, lancer register-menu.ps1 pour le détail' -ForegroundColor Red
}
Start-Process "$dest\dotplayer.exe"
