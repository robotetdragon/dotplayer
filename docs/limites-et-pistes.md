---
title: Limites et pistes
date: 2026-12-18
tags: [oto-player, roadmap]
icon: LiMilestone
---

# Limites et pistes

## Limites connues

- **Formats** : pas de WMA. L'Opus multicanal (plus de 2 canaux) n'est pas pris en charge.
- **YouTube** :
  - environ 3 s avant le premier son ;
  - le morceau entier est gardé en mémoire (≈ 1 Mo par minute) ;
  - un seek au-delà de ce qui est téléchargé attend que les données arrivent ;
  - dépend de yt-dlp, mis à jour automatiquement chaque semaine ([YouTube](youtube.md#mise-à-jour-de-yt-dlp)).
- **Menu Windows 11** : il faut un disque NTFS. Le mode développeur n'est plus nécessaire avec le MSI (paquets signés) ; il le reste pour l'installation de développement (`install.ps1`).
- **Fenêtre dans la zone de notification** : elle reste listée par Alt+Tab, car elle est réduite et non masquée ([pourquoi](integration-windows.md#zone-de-notification)).
- **Chemins en dur** : `.cargo/config.toml` contient `C:\Users\chris\…`.
- **Certificat auto-signé** : Windows SmartScreen signale le MSI comme provenant d'un éditeur inconnu. Les menus sont installés pour l'utilisateur qui lance l'installation seulement. yt-dlp n'est pas inclus dans le MSI.
- **Mise à jour** : cherchée au démarrage (et quand on réactive la recherche dans l'onglet SYSTÈME). Un Oto Player laissé ouvert dans la zone de notification ne la voit pas.
- **Traductions** : l'anglais, l'espagnol et l'allemand n'ont pas été relus par une personne dont c'est la langue.
- **Changement de fréquence en cours de morceau** : ignoré, puisque `current_frame_len` vaut `None`. C'est rare dans les fichiers réels.
- **Pochettes** : les pochettes d'album ne sont pas affichées.

## Pistes

- Précharger le flux du morceau YouTube suivant pour un enchaînement sans attente.
- Afficher la pochette (tags locaux, miniature YouTube) en dot-matrix sur l'écran.
- Inclure yt-dlp dans le MSI, ou proposer son installation.
- Publier sur winget (dépôt public de Microsoft) avec un certificat reconnu.
- Lecture sans blanc entre morceaux (gapless) en ajoutant le morceau suivant au même `Sink`.
- Faire calculer à `install.ps1` les chemins au lieu de les écrire en dur.

## Idées écartées

- **Bandeau sur la barre des tâches** (décembre 2026) : Windows 11 ne permet plus d'insérer un élément dans la barre (plus de *deskbands*). La seule voie est une fenêtre toujours au premier plan posée par-dessus la barre, qu'il faut repasser devant la barre à intervalles réguliers. Commencé puis abandonné à la demande ; le code a été retiré. Alternatives notées : panneau ouvert depuis l'icône de notification, widget du panneau Widgets (Win+W).

Related: [YouTube](youtube.md), [Intégration Windows](integration-windows.md), [Moteur audio](moteur-audio.md)
