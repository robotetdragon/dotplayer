---
title: Documentation Oto Player
date: 2026-12-18
tags: [oto-player, index]
icon: LiBookOpen
---

# Documentation Oto Player

Oto Player est un lecteur de musique Windows en Rust : fichiers locaux et streaming YouTube, interface « appareil » à écran dot-matrix, intégration poussée à Windows (clic droit, touches média, barre des tâches, zone de notification).

## Comprendre

- [Architecture](architecture.md) : à lire en premier. Les modules, les threads, le trajet d'un morceau du clic à la carte son.
- [Moteur audio](moteur-audio.md) : rodio, le décodeur symphonia maison, le visualiseur. Pour toucher à la lecture ou au son.
- [YouTube](youtube.md) : recherche, playlists, streaming via yt-dlp. Pour comprendre pourquoi yt-dlp télécharge lui-même.
- [Intégration Windows](integration-windows.md) : menus clic droit (classique et Windows 11), instance unique, contrôles média, miniature, zone de notification, icône.
- [Interface](interface.md) : direction visuelle, police dot-matrix, composants, raccourcis, langues.
- [Mise à jour en un clic](mise-a-jour.md) : comment une nouvelle version est trouvée, vérifiée et installée.

## Construire et maintenir

- [Compilation et installation](compilation-et-installation.md) : toolchain GNU, MinGW, scripts `install.ps1` et `register-menu.ps1`.
- [Référence : arguments, fichiers, registre](reference.md) : à consulter pour un chemin, une clé de registre, un CLSID ou un argument de ligne de commande.
- [Journal des problèmes résolus](journal-des-problemes.md) : chaque bug rencontré, sa cause et sa correction. À lire avant de « simplifier » un contournement.
- [Limites et pistes](limites-et-pistes.md) : ce qui ne marche pas encore et les idées d'évolution.

## Vues et outils du coffre

- [Tableau de bord](tableau-de-bord.md) : vues Dataview, avec toutes les notes et le fichier de code expliqué par chacune. Dans Obsidian seulement.
- [Maquette des cassettes](maquettes/maquette-cassettes.html) : la file en cassettes et le visualiseur à bobines, validés avant d'être codés.
- [Maquette des étiquettes](maquettes/maquette-etiquettes.html) : les variantes essayées pour la cassette ouverte.
- Oto Design, le design system : couleurs, textes, formes, composants, symboles et éléments graphiques, communs à Oto Player et Oto Reader. Il est hors du coffre, dans le dossier voisin `../design-system` : [où le trouver et comment le regénérer](coffre-obsidian.md#le-design-system).
- [Le coffre Obsidian](coffre-obsidian.md) : extensions installées, propriétés des notes (`icon`, `sources`) et comment tenir le tout à jour.

Up: [README du projet](../README.md)
