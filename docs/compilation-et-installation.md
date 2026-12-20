---
title: Compilation et installation
date: 2026-12-18
tags: [dotplayer, build, rust, mingw]
icon: LiHammer
sources: [Cargo.toml, build.rs, .cargo/config.toml, install.ps1, register-menu.ps1, packaging/build-msi.ps1, packaging/dotplayer.wxs, packaging/test-install.ps1]
---

# Compilation et installation

## Outils

| Outil | Installation | Rôle |
|---|---|---|
| Rust `stable-x86_64-pc-windows-gnu` | `winget install Rustlang.Rustup`, puis `rustup set default-host x86_64-pc-windows-gnu` et `rustup default stable-x86_64-pc-windows-gnu` | compilateur, sans Visual Studio |
| MinGW-w64 (WinLibs) | `winget install BrechtSanders.WinLibs.POSIX.UCRT` | `dlltool` et l'assembleur pour les imports Windows, `windres` pour l'icône |
| yt-dlp | `winget install yt-dlp.yt-dlp` | YouTube, à l'exécution |
| Deno | `winget install DenoLand.Deno` | repli de yt-dlp pour certaines vidéos |

Le `dlltool` fourni avec la toolchain Rust GNU ne suffit pas : il appelle un assembleur `as` absent. Il faut MinGW complet dans le `PATH`.

## Compiler

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;<WinLibs>\mingw64\bin;$env:PATH"
cargo build --release                 # dotplayer.exe
cd shellext; cargo build --release    # dotplayer_shell.dll
```

`<WinLibs>` se trouve sous `%LOCALAPPDATA%\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_…`.

Le dossier `target` est **hors de Nextcloud**, dans `C:\Users\chris\.cargo\targets\dotplayer` (`.cargo/config.toml`), pour ne pas synchroniser plusieurs Go. Les deux crates y écrivent.

## Installateur MSI (version normale)

`packaging\build-msi.ps1` produit `dist\DotPlayer-<version>.msi`, signé. Étapes :

1. compile l'exe et la DLL (`-NoBuild` pour sauter cette étape) ;
2. prépare `msi-stage\` dans le dossier `target` : exe, DLL, `dotplayer.ico`, et les manifestes et logos des paquets, écrits par `dotplayer.exe --package-assets` ;
3. signe l'exe et la DLL, empaquette `pkg-play.msix` et `pkg-queue.msix` (`makeappx pack /nv`, paquets « sparse ») puis les signe ;
4. construit le MSI avec WiX (`packaging\dotplayer.wxs`) et le signe.

Le MSI, à l'installation (droits administrateur demandés une fois) :
- copie les fichiers dans `C:\Program Files\DotPlayer` et crée le raccourci du menu Démarrer ;
- ajoute le certificat au magasin **Personnes autorisées** de l'ordinateur (`certutil -addstore TrustedPeople`) ;
- lance `dotplayer.exe --register --quiet` **sous le compte de l'utilisateur** : menu classique dans HKCU, puis `Add-AppxPackage -Path pkg-*.msix -ExternalLocation <Program Files\DotPlayer>`. Les paquets étant signés par un certificat approuvé, **le mode développeur n'est plus nécessaire** ;
- à la désinstallation : retire les paquets et les menus, puis le certificat (sauf lors d'une mise à jour).

Les menus sont propres à chaque utilisateur : un autre compte de la machine les ajoute avec SYSTÈME → INSTALLER. Le résultat de `--register --quiet` est écrit dans `%TEMP%\dotplayer-install.log`. `packaging\test-install.ps1` remplace l'installation de développement par le MSI et affiche l'état du certificat, des paquets et des menus.

### Outils du MSI

Dans `%USERPROFILE%\.dotplayer-build`, hors de Nextcloud, sans droits administrateur :

| Dossier | Contenu | Origine |
|---|---|---|
| `dotnet\` | SDK .NET 8 (nécessaire à WiX) | `dotnet-install.ps1 -Channel 8.0` (script Microsoft signé) |
| `wix\` | WiX 5.0.2 et l'extension `WixToolset.Util.wixext` (dans `%USERPROFILE%\.wix`) | `dotnet tool install wix --version 5.0.2` ; WiX 6 demanderait d'accepter une licence payante (OSMF) |
| `sdk\` | `makeappx.exe`, `signtool.exe` | paquet NuGet `Microsoft.Windows.SDK.BuildTools` 10.0.28000 |
| `signing\` | `dotplayer.pfx`, `dotplayer.cer`, `password.txt` | certificat auto-signé `CN=DotPlayer`, RSA 3072, valable jusqu'en 2036, empreinte `4770951B…C35D0664` |

> [!IMPORTANT]
> Le sujet du certificat (`CN=DotPlayer`) doit rester identique à l'éditeur déclaré dans les manifestes, sinon Windows refuse les paquets. La clé privée (`.pfx`) reste hors du dossier synchronisé : toute personne qui l'a peut signer des paquets acceptés par les machines où DotPlayer est installé.

## Publier une version

Les versions installées cherchent le fichier `DotPlayer-<version>.msi` sous l'étiquette `v<version>` : garder ces noms, sinon elles ne voient pas la nouvelle ([Mise à jour en un clic](mise-a-jour.md)).

Le dépôt public est [github.com/robotetdragon/dotplayer](https://github.com/robotetdragon/dotplayer) (licence MIT). Pour une nouvelle version :

1. augmenter `version` dans `Cargo.toml` (elle donne aussi celle du MSI et des paquets) ;
2. ajouter une section au [CHANGELOG](../CHANGELOG.md) ;
3. `packaging\build-msi.ps1`, puis commit et push ;
4. `gh release create v<version> dist\DotPlayer-<version>.msi --title "DotPlayer <version>" --notes-file <notes>` : le MSI devient téléchargeable depuis la page Releases ;
5. mettre à jour dans le README les deux liens directs vers le MSI (`releases/download/v<version>/DotPlayer-<version>.msi`).

Le dossier est sur un disque exFAT : git demande `safe.directory` pour ce chemin (`git config --global --add safe.directory D:/Nextcloud/play/dotplayer`).

## Installation de développement

`install.ps1`, à lancer dans un vrai terminal (voir l'avertissement plus bas). Paquets non signés : nécessite le mode développeur. Ne pas mélanger avec le MSI, car les deux enregistrent les mêmes paquets.

Étapes :

1. arrête DotPlayer et le `dllhost` qui garde la DLL du menu chargée ;
2. retire les paquets du menu Windows 11 ;
3. copie l'exe et la DLL dans `dist\` et dans `%LOCALAPPDATA%\Programs\DotPlayer` ;
4. lance `dotplayer.exe --register` depuis ce dossier (une fenêtre de confirmation s'affiche ; cliquer OK) ;
5. vérifie que les deux paquets sont enregistrés, puis relance le lecteur.

`register-menu.ps1` ré-enregistre seulement les paquets et affiche l'erreur détaillée en cas d'échec.

> [!WARNING]
> Lancé depuis l'environnement isolé de Claude Code, `--register` écrit dans une copie privée du registre, invisible pour l'Explorateur. Il faut le lancer depuis un terminal de l'utilisateur.

## Fichiers du dossier d'installation

- **MSI** (`C:\Program Files\DotPlayer`) : `dotplayer.exe`, `dotplayer_shell.dll`, `dotplayer.ico`, `dotplayer.cer`, `pkg-play.msix`, `pkg-queue.msix`, tous signés sauf l'icône. Rien n'y est écrit ensuite.
- **Développement** (`%LOCALAPPDATA%\Programs\DotPlayer`) : `dotplayer.exe`, `dotplayer_shell.dll`, `dotplayer.ico`, et pour chacun des dossiers `pkg-play\` et `pkg-queue\` un `AppxManifest.xml` et un `logo.png`, regénérés à chaque `--register`.

Related: [Intégration Windows](integration-windows.md), [Référence](reference.md), [Journal des problèmes résolus](journal-des-problemes.md)
