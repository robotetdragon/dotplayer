---
title: Le coffre Obsidian
date: 2026-12-26
tags: [oto-player, obsidian, documentation]
icon: LiPuzzle
---

# Le coffre Obsidian

Le dossier du projet est aussi un coffre Obsidian. Le dossier `docs/` contient la documentation ; `src`, `shellext`, `dist` et `.cargo` sont exclus du graphe et de la recherche (`.obsidian/app.json`).

Le dossier parent s'ouvre aussi comme un coffre, qui réunit Oto Player, Oto Reader et Oto Design ; sa porte d'entrée est `OTO.md`. Les tableaux de bord cherchent les notes par étiquette (`#oto-player`), pour marcher dans les deux : toute nouvelle note doit porter cette étiquette.

## Extensions et thème

| Extension | Version | Usage dans ce coffre |
|---|---|---|
| **Dataview** | 0.5.68 | [Tableau de bord](tableau-de-bord.md) : liste des notes, code couvert par chaque note, regroupement par thème, dernières modifications. |
| **Iconize** | 2.14.7 | Une icône Lucide par note, lue dans la propriété `icon` (réglage « icône dans le frontmatter » activé), et une icône sur le dossier `docs`. L'icône s'affiche aussi au-dessus du titre. |
| **HTML Reader** | 1.0.20 | Ouvre dans Obsidian les pages HTML de `docs/`, comme la [maquette des cassettes](maquettes/maquette-cassettes.html). |
| Thème **Obsidianotion** | 2.0.4 | Apparence du coffre ; aucun réglage propre à Oto Player. |

## Rangement de `docs/`

| Dossier | Contenu |
|---|---|
| `docs/` | les notes, avec l'[index](INDEX.md) comme porte d'entrée |
| `maquettes/` | les maquettes HTML validées avant d'être codées |
| `images/` | captures et schémas |

## Propriétés des notes

| Propriété | Sert à |
|---|---|
| `title`, `date` | titre et date de dernière révision |
| `tags` | regroupement par thème (Dataview, panneau des tags) |
| `icon` | icône Iconize, par exemple `LiAudioWaveform` (nom Lucide en PascalCase préfixé de `Li`) |
| `sources` | fichiers de code que la note explique ; alimente le tableau « Quel fichier de code est expliqué où » |
| `aliases` | autre nom de la note (ex. « Référence ») |

Quand une note explique un nouveau fichier de code, ajouter ce fichier dans sa propriété `sources` : le tableau de bord se met à jour seul.

## Le design system

Oto Design, le design system commun à Oto Player et Oto Reader, est hors de ce coffre, dans le dossier voisin `../design-system` (présentation dans son `README.md`), avec son propre dépôt git local. Obsidian ne suit pas les liens qui sortent du coffre : ouvrir ses pages dans un navigateur.

`apercu-visuel.html` est **généré** à partir des sources de ce dossier : couleurs et mesures de `tokens.json`, symboles et glyphes de `bundle.js`, dessins de `elements/`. Après un changement, le regénérer plutôt que de le modifier à la main. Depuis la racine du projet : `python ../design-system/page.py`, et `python ../design-system/animations.py` pour `animations.html`.

## Lecture hors d'Obsidian

Les liens sont des liens markdown relatifs, ils marchent aussi sur GitHub et dans VS Code. Les blocs Dataview y apparaissent comme du code, et les icônes comme une simple propriété : l'[index](INDEX.md) reste la porte d'entrée statique.

Related: [Documentation Oto Player](INDEX.md), [Tableau de bord](tableau-de-bord.md), [Interface](interface.md)
