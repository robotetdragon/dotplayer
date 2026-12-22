---
title: Architecture
date: 2026-12-18
tags: [dotplayer, architecture]
icon: LiNetwork
sources: [src/main.rs, src/app.rs, src/library.rs]
---

# Architecture

## Vue d'ensemble

Un seul exécutable `dotplayer.exe` (Rust, egui/eframe), plus une DLL `dotplayer_shell.dll` chargée par l'Explorateur pour le menu clic droit de Windows 11. Le lecteur joue des fichiers locaux et des vidéos YouTube via l'exécutable externe `yt-dlp`.

| Module | Rôle |
|---|---|
| `src/main.rs` | Arguments (`--register`, `--probe`…), instance unique, création de la fenêtre sans bordure |
| `src/app.rs` | Toute l'interface et la logique de file : lecture, suivant, aléatoire, onglets, persistance |
| `src/player.rs` | Moteur audio : sortie rodio, chargement en thread, visualiseur, mode diagnostic |
| `src/decoder.rs` | Décodeur symphonia exposé comme source rodio |
| `src/pipe_stream.rs` | Flux `Read + Seek` alimenté par la sortie standard de yt-dlp |
| `src/youtube.rs` | Appels yt-dlp : recherche, playlists, ouverture du flux |
| `src/app/` | Morceaux de l'interface : `bobines.rs` (magnétophone), `visu.rs` (spectres, oscilloscope), `icones.rs` |
| `src/liste.rs` | La file, son découpage en cassettes (gardé en mémoire) et le suivi des rangs |
| `src/library.rs` | Modèle `Track`, scan des dossiers envoyé dossier par dossier, tags (lofty) lus sur plusieurs fils |
| `src/os.rs` | Registre (clic droit), paquets du menu Windows 11, IPC instance unique, SMTC |
| `src/taskbar.rs` | Boutons de miniature, zone de notification, icône de fenêtre, coins arrondis |
| `src/hotkeys.rs` | Raccourcis globaux (`RegisterHotKey`), saisie et libellés |
| `src/maj.rs` | [Mise à jour en un clic](mise-a-jour.md) |
| `src/langue.rs` | Langue de l'appli, traduction des textes ([Interface](interface.md#langues)) |
| `src/textes.rs` | Tous les textes, dans les quatre langues |
| `src/essai.rs` | Pilotage de la fenêtre pour les essais, absent de la version finale |
| `src/icon.rs` | Icône dessinée par code, partagée avec `build.rs` |
| `src/dotmatrix.rs` | Police 5×7 en points, texte défilant |
| `src/theme.rs` | Palettes Clair / Sombre / Phosphore, couleur d'accent, polices Windows |
| `build.rs` | Intègre l'icône dans l'exe (ressource Windows via `windres`) |
| `shellext/` | Crate séparé : la DLL `IExplorerCommand` du menu Windows 11 |
| `packaging/` | Installateur MSI : source WiX, script de construction et de signature, script de test |

## Threads

- **Thread UI** (egui) : possède l'état de la file, le `Sink` rodio, les contrôles média. Tout passe par lui ; les autres threads envoient des messages par canal puis appellent `ctx.request_repaint()`.
- **Thread audio** (cpal, géré par rodio) : tire les échantillons du décodeur. Rien de bloquant ne doit s'y produire. Voir [Moteur audio](moteur-audio.md).
- **Thread de chargement** (un par morceau) : ouvre le fichier ou lance yt-dlp, construit le décodeur, renvoie le résultat avec un numéro de génération. Un résultat dont la génération est périmée (l'utilisateur a déjà changé de morceau) est ignoré.
- **Thread scanner** (unique) : traite dans l'ordre les demandes « lire / ajouter » (dossiers, fichiers, URL). Il renvoie chaque demande en plusieurs morceaux (`JobDone` : `first`, `last`, avancement) : le premier applique le mode, les suivants s'ajoutent à la file. Les tags d'un lot sont lus sur 8 fils de courte durée (`std::thread::scope`). L'ordre compte, voir [Intégration Windows](integration-windows.md#instance-unique).
- **Thread IPC** : écoute `127.0.0.1:47811` pour les demandes des autres instances.
- **Threads yt-dlp** : recherche, lecture de stdout et stderr du processus de streaming.

La boucle egui tourne aussi fenêtre réduite. C'est elle qui détecte la fin d'un morceau et enchaîne : une fenêtre vraiment masquée n'enchaînerait plus. D'où le choix fait pour la [zone de notification](integration-windows.md#zone-de-notification).

## Trajet d'un morceau

![Trajet d'un morceau : interface, chargement et audio](images/trajet-morceau.svg)

1. Une action (double-clic, clic droit dans l'Explorateur, touche média…) aboutit à `App::play_index`.
2. `Player::load` incrémente la génération, arrête le `Sink` précédent et lance le thread de chargement.
3. Le thread ouvre la source (fichier, ou [flux yt-dlp](youtube.md)), crée un `AudioDecoder` et le renvoie.
4. `Player::poll` (à chaque frame) crée un nouveau `Sink`, y ajoute le décodeur enveloppé dans `Tap`, qui recopie le signal vers le visualiseur.
5. Quand le `Sink` est vide, `poll` renvoie `Ended` et l'application passe au suivant selon les modes aléatoire et répétition.

Un nouveau `Sink` par morceau évite les problèmes de position et d'état de rodio après un `stop()`.

## Persistance

eframe enregistre toutes les 15 s et à la fermeture (`Saved` dans `app.rs`) : la file, l'index courant, le volume, le thème et l'accent, les modes aléatoire et répétition, le mini-lecteur, la visualisation de l'écran (`viz`), la position et la taille du lecteur complet (`win`), les raccourcis globaux, la date de la dernière vérification de yt-dlp et l'option « fermer dans la zone de notification ». Les nouveaux champs ont une valeur par défaut (`#[serde(default)]`) pour relire les anciennes sauvegardes.

Related: [Moteur audio](moteur-audio.md), [YouTube](youtube.md), [Intégration Windows](integration-windows.md), [Interface](interface.md)
