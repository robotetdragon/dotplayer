# Test local du MSI : remplace l'installation de développement (install.ps1) par le MSI,
# puis affiche l'état du certificat, des paquets et des menus.
$ErrorActionPreference = 'Continue'
$proj = Split-Path $PSScriptRoot -Parent
$msi = Get-ChildItem (Join-Path $proj 'dist') -Filter 'DotPlayer-*.msi' | Sort-Object LastWriteTime | Select-Object -Last 1
Get-Process dotplayer -ErrorAction SilentlyContinue | Stop-Process -Force
Get-AppxPackage 'DotPlayer.ShellExt*' | Remove-AppxPackage
$log = Join-Path $proj 'dist\msi-install.log'
Write-Host "Installation de $($msi.Name)… (accepter la demande d'autorisation Windows)"
$p = Start-Process msiexec.exe -ArgumentList '/i', "`"$($msi.FullName)`"", '/qb', '/l*v', "`"$log`"" -Wait -PassThru
Write-Host "msiexec : code $($p.ExitCode)"
$cert = Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object Subject -eq 'CN=DotPlayer'
Write-Host "Certificat approuvé : $([bool]$cert)"
Get-AppxPackage 'DotPlayer.ShellExt*' | ForEach-Object { Write-Host "Paquet : $($_.Name) $($_.Version) signature=$($_.SignatureKind) dossier=$($_.InstallLocation)" }
$cmd = (Get-ItemProperty 'HKCU:\Software\Classes\Directory\shell\DotPlayer.Play\command' -ErrorAction SilentlyContinue).'(default)'
Write-Host "Menu classique : $cmd"
$reg = Join-Path $env:TEMP 'dotplayer-install.log'
if (Test-Path $reg) { Write-Host "Enregistrement : $(Get-Content $reg -Raw -Encoding UTF8)" }
