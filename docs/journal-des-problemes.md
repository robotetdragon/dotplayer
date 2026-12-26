---
title: Journal des problèmes résolus
date: 2026-12-18
tags: [oto-player, bugs, journal]
icon: LiBug
---

# Journal des problèmes résolus

Chaque entrée donne le symptôme, la cause, la correction et la façon dont elle a été vérifiée. Avant de « simplifier » un contournement, lire l'entrée qui l'explique.

## La lecture YouTube ne marche pas

- **Symptôme** : l'écran reste sur « LOAD ».
- **Cause 1** : les URL googlevideo donnent 403 hors de yt-dlp (testé avec curl, en IPv4 et IPv6, en-tête Range ou paramètre `range=`).
- **Cause 2** : le `Decoder` de rodio panique sur les m4a fragmentés. La panique tuait le thread de chargement sans renvoyer d'erreur.
- **Correction** :
  - yt-dlp streame sur stdout ([YouTube](youtube.md)) ;
  - décodeur symphonia maison ([Moteur audio](moteur-audio.md)) ;
  - chargement protégé par `catch_unwind`.
- **Vérifié** : `--probe` décode et fait avancer puis reculer dans deux vidéos.

## Démarrage YouTube en 13 s

- **Cause** :
  - deux appels yt-dlp (extraction, puis téléchargement) ;
  - le solveur JavaScript Deno (+5 s) ;
  - symphonia qui parcourait tout le fichier avant de jouer (+2,5 s).
- **Correction** : un seul appel, d'abord avec `--no-js-runtimes`, et le flux déclaré non seekable pendant le sondage.
- **Vérifié** : ≈ 3 s, avec l'avance et le retour toujours fonctionnels.

## Grésillement sur YouTube

- **Cause** : `current_frame_len()` renvoyait la taille du paquet, ou 1 quand le tampon était vide. Le rééchantillonneur de rodio (44,1 → 48 kHz) était donc recréé en permanence.
- **Correction** : renvoyer `None`, et réserver d'un coup la mémoire du tampon de téléchargement.
- **Vérifié** : sortie rééchantillonnée comparée à une référence, 903 480 / 960 000 échantillons différents avant, 2 après (arrondis).

## Le clic droit n'apparaît pas

- **Cause** : l'instance qui a installé les entrées avait été lancée depuis l'environnement isolé de Claude Code. Ses écritures au registre allaient dans une copie privée.
- **Correction** : enregistrer depuis un terminal de l'utilisateur (`install.ps1`).

## Pas d'entrée dans le menu principal de Windows 11

- **Cause** : ce menu n'accepte que des gestionnaires `IExplorerCommand` appartenant à un paquet.
- **Correction** : DLL COM et paquet sparse, enregistré sans signature grâce au mode développeur ([Intégration Windows](integration-windows.md#menu-principal-de-windows-11)).

## « Windows cannot deploy to path dist of file system type exFAT »

- **Cause** : le disque D: est en exFAT, et Windows refuse d'y enregistrer un paquet.
- **Correction** : installation dans `%LOCALAPPDATA%\Programs\DotPlayer` (NTFS).

## Les deux actions regroupées dans un sous-menu « Oto Player »

- **Cause** : Windows 11 regroupe les commandes d'un même paquet.
- **Correction** : un paquet par action.

## Boutons et champ qui débordent à droite

- **Cause** : largeurs calculées à la main (champ + GO) plus grandes que la place disponible, ce qui élargissait tout le panneau ; l'espacement du bloc RND/RPT était compté deux fois.
- **Correction** : mise en page `right_to_left` + `add_sized`, et calcul de l'espace corrigé ([Interface](interface.md#mise-en-page--règles-apprises)).

## Coins noirs autour de l'icône dans la barre des tâches

- **Cause** : winit 0.30 construit le masque ET de l'icône avec un octet par pixel au lieu d'un bit.
- **Correction** : icône intégrée à l'exe (`build.rs` + `windres`), avec un vrai masque, et appliquée par `WM_SETICON`.

## Cacher la fenêtre arrête la file

- **Constat** (mesuré avant d'écrire la zone de notification) : une fenêtre masquée ne reçoit plus de frames egui, alors qu'une fenêtre réduite si.
- **Choix** : « cacher » = réduire + `DeleteTab`.

## Fenêtre rouverte minuscule en haut à gauche

- **Cause** : eframe enregistre la géométrie de la fenêtre même quand elle est réduite (zone de notification), puis la réapplique au lancement suivant ; `persist_window: false` n'empêche que l'enregistrement, pas la relecture.
- **Correction** : `persist_window: false`, géométrie du lecteur complet mémorisée par l'appli (`win`, seulement fenêtre non réduite), clé `window` d'eframe vidée à chaque sauvegarde, taille par défaut appliquée s'il n'y a rien.
- **Vérifié** : une instance de test dont la clé eframe valait 158 × 64 s'ouvre en 440 × 780.

## Panique « attempt to subtract with overflow » dans rodio (debug)

- **Cause** : borne basse 0 renvoyée par `size_hint` ; le convertisseur de canaux de rodio 0.20 calcule `borne − position`.
- **Correction** : borne basse jamais nulle tant que le flux continue ([Moteur audio](moteur-audio.md#borne-size_hint)).

## Capitales trop hautes dans les chips

- **Cause** : `Align2::CENTER_CENTER` centre la hauteur de ligne complète.
- **Correction** : `caps_text`, décalage de 12 % de la taille de police ([Interface](interface.md#mise-en-page--règles-apprises)).

## Raccourci du menu Démarrer sans icône (MSI 0.2.0)

**Symptôme** : Oto Player apparaît dans « Récent » du menu Démarrer avec une icône de fichier blanc.
**Cause** : dans WiX, l'`Id` d'un élément `<Icon>` sert de nom au fichier copié dans `C:\Windows\Installer\{code produit}\`. Avec `Id="DotPlayerIcon"`, ce fichier n'avait pas d'extension et le shell ne savait pas le lire.
**Correction** : `Id="dotplayer.ico"` (l'extension est obligatoire), MSI 0.2.1.

## WiX refuse le fichier source

**Symptôme** : `WIX0104 : An XML comment cannot contain '--'`.
**Cause** : un commentaire XML citait `--register --quiet`.
**Correction** : ne pas écrire `--` dans les commentaires du `.wxs`.

## Script de build : erreurs fantômes sous PowerShell 5.1

- Avec `$ErrorActionPreference='Stop'`, la progression que cargo écrit sur stderr devient une erreur fatale. On utilise `'Continue'` et on teste `$LASTEXITCODE`.
- `dotplayer.exe` est une application fenêtrée : PowerShell n'attend pas sa fin. Sans `Start-Process -Wait`, les manifestes n'existaient pas encore au moment de les signer.

## Le « 1 » de la répétition chevauche les flèches

**Symptôme** : en mode « répéter le morceau », l'icône de boucle était illisible.
**Cause** : la boucle fermée de 15 × 10 px avait ses flèches au milieu des côtés, là où se dessine le « 1 ».
**Correction** : boucle ouverte aux coins, flèches placées dans les ouvertures, « 1 » seul au centre (`icon_repeat`).

## « VOL » touche le temps restant dans le mini-lecteur

**Symptôme** : « VOL 052-00:23 » collés sur la ligne des temps.
**Cause** : le volume était centré sans tenir compte de la largeur des deux temps ; dans les 340 px du mini-lecteur, il n'y a pas la place.
**Correction** : le volume n'est dessiné que s'il tient entre les deux temps, avec 10 px de marge de chaque côté.

## Clic simple et double-clic sur l'écran

**Problème** : le clic simple change de visualisation et le double-clic bascule le mini-lecteur ; un double-clic commence par un clic simple.
**Solution** : le clic simple est mis en attente 320 ms (`viz_click`) et annulé si un double-clic arrive.

Related: [Moteur audio](moteur-audio.md), [YouTube](youtube.md), [Intégration Windows](integration-windows.md), [Compilation et installation](compilation-et-installation.md)

## Plantage sur un fichier à 22 kHz

- **Symptôme** : Oto Player se ferme dès le début d'un morceau échantillonné à 22 050 Hz (code de sortie 101).
- **Cause** : le spectre répartit 24 bandes de 45 Hz à 15 kHz sur une FFT de 1024 points. Sous 30 kHz, les bandes du haut tombent au-delà de la moitié de la FFT, et l'indice de début dépassait celui de fin.
- **Correction** : l'indice de début est calé entre 1 et la dernière case utile (`Spectrum::update`).
- **Vérifié** : dossiers de WAV mono à 22 050 Hz joués dans la vraie fenêtre (`DOTPLAYER_ESSAI`).

## Un gros dossier met longtemps à démarrer

- **Symptôme** : avec beaucoup de sous-dossiers, rien ne joue ni ne s'affiche pendant de longues secondes.
- **Cause** : tout l'arbre était parcouru et chaque tag lu, sur un seul fil, avant d'envoyer la file.
- **Correction** : `library::scan_par_dossiers` liste d'abord les fichiers, envoie le premier dossier seul puis des lots d'environ 64 fichiers, tags lus sur 8 fils. Le premier morceau reçu applique le mode (remplacer ou ajouter), les suivants s'ajoutent sans toucher à la lecture.
- **Vérifié** : test `scan_envoie_dossier_par_dossier`, et essai dans la fenêtre.
