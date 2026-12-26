---
title: "Référence : arguments, fichiers, registre"
date: 2026-12-26
tags: [oto-player, reference]
aliases: [Référence]
icon: LiListTree
sources: [src/main.rs, src/os.rs, src/library.rs, src/maj.rs]
---

# Référence : arguments, fichiers, registre

## Ligne de commande

| Commande | Effet |
|---|---|
| `dotplayer.exe` | ouvre le lecteur, ou met au premier plan celui qui tourne déjà |
| `dotplayer.exe <dossier/fichier/URL>…` | remplace la file et joue |
| `dotplayer.exe --enqueue <…>` (`-e`) | ajoute à la file |
| `dotplayer.exe --quit` | ferme vraiment le lecteur ouvert (`--dev --quit` pour l'instance de test) ; sans effet s'il n'y en a pas |
| `dotplayer.exe --register` | installe le menu classique et le menu Windows 11, puis affiche une confirmation |
| `dotplayer.exe --unregister` | retire tout |
| `… --register --quiet`, `… --unregister --quiet` | sans fenêtre de message (utilisé par le MSI) ; résultat dans `%TEMP%\dotplayer-install.log`, code de sortie 2 en cas d'échec |
| `dotplayer.exe --package-assets <dossier>` | écrit les manifestes, logos et l'icône des paquets (construction du MSI) |
| `dotplayer.exe --mise-a-jour <msi> <exe>` | usage interne : installe une nouvelle version puis rouvre le lecteur ([Mise à jour en un clic](mise-a-jour.md)) |
| `dotplayer.exe --a-jour`, `--maj-ratee` | usage interne : affiche le résultat de la mise à jour à l'ouverture |
| `dotplayer.exe --probe <id YouTube \| fichier>` | diagnostic de décodage (console en version debug) |
| `dotplayer.exe --dev [<…>]` | instance de test indépendante : pas d'instance unique, état sauvegardé à part (`%APPDATA%\dotplayer-dev`) |

Variables d'environnement : `DOTPLAYER_DEBUG=1` affiche les temps de yt-dlp et la méthode utilisée ; `DOTPLAYER_YT_FORMAT` remplace le sélecteur de format YouTube. Celles des essais de mise à jour sont dans [Mise à jour en un clic](mise-a-jour.md#essayer-sans-publier).

## Ancien nom

Oto Player s'appelait DotPlayer jusqu'au 26 décembre 2026. Seul le nom affiché a changé (`os::APP`). Les identifiants gardent l'ancien, parce que les versions installées et Windows les cherchent sous ce nom :

| Gardé | Ce qui casserait |
|---|---|
| `DotPlayer-<version>.msi`, dépôt `robotetdragon/dotplayer` | la mise à jour en un clic des versions installées |
| certificat `CN=DotPlayer` | la vérification de signature |
| `%APPDATA%\DotPlayer` (`os::DONNEES`) | la file et les réglages seraient perdus |
| `DotPlayer.Play`, `DotPlayer.ShellExt` | des entrées en double au clic droit |
| `dotplayer.exe`, `C:\Program Files\DotPlayer`, variables `DOTPLAYER_…` | les associations de fichiers et les scripts |

## Emplacements

| Quoi | Où |
|---|---|
| Installation (MSI) | `C:\Program Files\DotPlayer` |
| Installation (développement) | `%LOCALAPPDATA%\Programs\DotPlayer` |
| Outils et certificat de construction | `%USERPROFILE%\.dotplayer-build` |
| Journal d'installation | `%TEMP%\dotplayer-install.log` (enregistrement des menus) ; `dist\msi-install.log` (test-install.ps1) |
| Sortie de compilation copiée | `dist\` (sur D:, exFAT : pas de paquet possible ici) |
| Compilation | `C:\Users\chris\.cargo\targets\dotplayer\{debug,release}` |
| État sauvegardé (eframe) | `%APPDATA%\DotPlayer\data\app.ron` ; `%APPDATA%\dotplayer-dev\data\app.ron` pour `--dev` |
| Mise à jour en cours | `%TEMP%\dotplayer-maj` (retiré à l'ouverture suivante) |
| Fichiers temporaires YouTube | `%TEMP%\dotplayer\<id>.meta` (supprimés après lecture) |

## Registre (HKCU\Software\Classes)

- `DotPlayer.Play` sous `Directory\shell`, `Directory\Background\shell`, `Drive\shell` et `SystemFileAssociations\audio\shell` ;
- `Applications\dotplayer.exe` : FriendlyAppName, DefaultIcon, `shell\open\command`, SupportedTypes.

## Paquets et COM

| Paquet | Verbe | CLSID |
|---|---|---|
| `DotPlayer.ShellExt` | Lire avec Oto Player | `285928b6-cc16-4015-9123-b8cf6be44d7e` |

Éditeur du paquet : `CN=DotPlayer`. Signés (MSI) ou non signés en mode développeur (`install.ps1`).

MSI : UpgradeCode `e93ffbc3-abb4-47ba-b488-dd30142ee89f`, installation par machine, version = celle de `Cargo.toml`.

## IPC

TCP `127.0.0.1:47811`, protocole texte : `DOTPLAYER/1\n<play|enqueue|focus|quit>\n<élément>\n…`. L'instance de test (`--dev`) écoute sur le port 47812.

## Extensions audio reconnues

mp3, flac, wav, ogg, oga, opus, m4a, aac, mp4, alac, aif, aiff, caf, mka, webm. La liste est dans `library::AUDIO_EXT` ; une copie dans `shellext/src/lib.rs` doit rester identique.

Related: [Compilation et installation](compilation-et-installation.md), [Intégration Windows](integration-windows.md)
