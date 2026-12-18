# Ré-enregistre les paquets du menu Windows 11 (un par action) depuis le dossier
# d'installation et affiche l'erreur détaillée en cas d'échec.
$dest = Join-Path $env:LOCALAPPDATA 'Programs\DotPlayer'
Get-AppxPackage 'DotPlayer.ShellExt*' | Remove-AppxPackage
foreach ($p in 'pkg-play', 'pkg-queue') {
    try {
        Add-AppxPackage -Register "$dest\$p\AppxManifest.xml" -ExternalLocation $dest -ErrorAction Stop
        Write-Host "$p : OK" -ForegroundColor Green
    } catch {
        Write-Host "$p : $($_.Exception.Message)" -ForegroundColor Red
        $m = [regex]::Match($_.Exception.Message, '[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}')
        if ($m.Success) { Get-AppPackageLog -ActivityID $m.Value | Select-Object -Last 15 | Format-List Message }
    }
}
