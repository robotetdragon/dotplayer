---
title: Intégration Windows
date: 2026-12-18
tags: [oto-player, windows, explorateur, registre, msix]
icon: LiMonitor
sources: [src/os.rs, src/taskbar.rs, src/icon.rs, shellext/src/lib.rs]
---

# Intégration Windows

## Menu clic droit classique

`dotplayer.exe --register` (ou SYSTÈME → INSTALLER) écrit sous `HKCU\Software\Classes` le verbe « Lire avec Oto Player » (`"exe" "%1"`) :

- `Directory\shell`, `Drive\shell`, `SystemFileAssociations\audio\shell` et `Directory\Background\shell` (`%V`) ;
- `Applications\dotplayer.exe` : entrée « Ouvrir avec » avec la liste des extensions prises en charge.

Pas besoin d'être administrateur. Sous Windows 11, ce verbe n'apparaissent que dans « Afficher d'autres options ».

## Menu principal de Windows 11

Windows 11 n'affiche dans son menu principal que les commandes fournies par un gestionnaire COM `IExplorerCommand` **appartenant à un paquet** (MSIX). Mise en place :

1. **La DLL** `dotplayer_shell.dll` (crate `shellext/`, crate `windows` 0.58). Deux classes COM :
   - `285928b6-cc16-4015-9123-b8cf6be44d7e` : Lire ;
   - `c6912f7b-3407-4308-a256-2185beb4b2c1` : Ajouter, gardé dans la DLL mais plus déclaré par aucun paquet.

   `GetState` masque l'entrée si la sélection ne contient ni dossier ni fichier audio. `Invoke` lance `dotplayer.exe` (même dossier que la DLL) **une seule fois** avec tous les chemins sélectionnés.
2. **Un paquet « sparse »**, `DotPlayer.ShellExt`. Son manifeste est généré dans `pkg-play\`, et son `ExternalLocation` est le dossier d'installation. Windows regroupe en sous-menu les commandes d'un même paquet ; avec une seule commande, l'entrée est directe. Le paquet `DotPlayer.ShellExt.Queue` (« Ajouter à la file », retiré) est désinstallé à chaque enregistrement.
3. **Enregistrement**, deux cas choisis par `register_modern` :
   - **paquets signés** (`pkg-play.msix` présent à côté de l'exe, livrés par le MSI) : `Add-AppxPackage -Path <msix> -ExternalLocation <dossier>`. Le certificat `CN=DotPlayer` est approuvé par l'installateur, donc **pas de mode développeur** ;
   - **sinon** (développement) : `Add-AppxPackage -Register <manifeste> -ExternalLocation <dossier>`, qui exige le **mode développeur**.

   La version des paquets suit celle de `Cargo.toml` (`0.2.0` → `0.2.0.0`) ; les anciens paquets sont retirés avant chaque enregistrement.
4. **Disque NTFS obligatoire** : Windows refuse de déployer un paquet sur un disque exFAT (`D:` sur cette machine). D'où l'installation dans `C:\Program Files\DotPlayer` (MSI) ou `%LOCALAPPDATA%\Programs\DotPlayer` (développement). Voir [Compilation et installation](compilation-et-installation.md#installateur-msi-version-normale).

Le bouton INSTALLER de l'application fait les deux, menu classique et menu Windows 11. En cas d'échec du second, le message l'indique ; `register-menu.ps1` montre l'erreur détaillée.

## Instance unique

La première instance écoute `127.0.0.1:47811`. Les suivantes envoient `DOTPLAYER/1`, le mode (`play`, `enqueue` ou `focus`) et les chemins, puis se ferment. Elles appellent `AllowSetForegroundWindow` pour que la fenêtre existante puisse passer au premier plan.

Le menu classique lance un processus par élément sélectionné. Une demande « lire » qui arrive moins de 2,5 s après une autre est donc convertie en « ajouter ». Le scanner traite les demandes **dans l'ordre**, sinon un ajout terminé avant le « lire » serait écrasé.

## Contrôles média (SMTC)

souvlaki branche la fenêtre sur les System Media Transport Controls : touches média du clavier et panneau média de Windows (titre, artiste, durée, lecture/pause/suivant/précédent, position). L'état est renvoyé à chaque changement et toutes les 5 s.

## Barre des tâches

- **Boutons de miniature** (`ITaskbarList3::ThumbBarAddButtons`) : précédent, lecture/pause, suivant, icônes claires ou sombres selon le thème de Windows. Les clics arrivent en `WM_COMMAND`, interceptés en sous-classant la fenêtre de winit (`SetWindowSubclass`). Les boutons sont remis en place après le message `TaskbarButtonCreated`.
- **Titre** de la fenêtre : « titre — Oto Player ».
- **Icône** (`src/icon.rs`, dessinée par code) : boîtier gris clair, écran noir arrondi, gros point orange au centre et couronne de points éteints (omise sous 32 px). Intégrée à l'exe par `build.rs` et appliquée par `WM_SETICON`. L'icône passée par winit avait un masque de transparence faux (un octet par pixel au lieu d'un bit), d'où des coins noirs.

## Zone de notification

Icône créée avec `Shell_NotifyIconW`, et recréée après le message `TaskbarCreated`, quand l'Explorateur redémarre.

- Clic gauche : afficher ou cacher la fenêtre.
- Clic droit : menu avec le titre en cours, Lecture/Pause, Suivant, Précédent, Afficher Oto Player et Quitter.
- Clic droit sur l'icône de la **barre des tâches** : Windows y met « Fermer la fenêtre », qui range Oto Player dans la zone de notification. `taskbar::menu_de_la_barre` ajoute « Quitter Oto Player » (`ICustomDestinationList`), qui lance `dotplayer.exe --quit` ; l'instance ouverte, prévenue par le canal de l'instance unique, se ferme vraiment.
- Infobulle : « titre — artiste ».
- ✕ et Alt+F4 envoient dans la zone de notification ; c'est une option de l'onglet SYSTÈME, activée par défaut.

**« Cacher » = réduire et retirer le bouton de la barre des tâches** (`ITaskbarList::DeleteTab`), jamais masquer : une fenêtre masquée ne reçoit plus de frames egui (0 image par seconde mesurée, contre ≈ 22 réduite), et la file s'arrêterait. Si la fenêtre est rouverte par Alt+Tab, le bouton est remis.

Related: [Architecture](architecture.md), [Compilation et installation](compilation-et-installation.md), [Référence](reference.md), [Journal des problèmes résolus](journal-des-problemes.md)
