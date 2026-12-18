---
title: Le coffre Obsidian
date: 2026-12-18
tags: [dotplayer, obsidian, documentation]
icon: LiPuzzle
---

# Le coffre Obsidian

Le dossier du projet est aussi un coffre Obsidian. Le dossier `docs/` contient la documentation ; `src`, `shellext`, `dist` et `.cargo` sont exclus du graphe et de la recherche (`.obsidian/app.json`).

## Extensions et thème

| Extension | Version | Usage dans ce coffre |
|---|---|---|
| **Dataview** | 0.5.68 | [Tableau de bord](tableau-de-bord.md) : liste des notes, code couvert par chaque note, regroupement par thème, dernières modifications. |
| **Iconize** | 2.14.7 | Une icône Lucide par note, lue dans la propriété `icon` (réglage « icône dans le frontmatter » activé), et une icône sur le dossier `docs`. L'icône s'affiche aussi au-dessus du titre. |
| **HTML Reader** | 1.0.20 | Ouvre [l'aperçu visuel](apercu-visuel.html) dans Obsidian : maquettes des trois thèmes, trajet d'un morceau, threads. |
| Thème **Obsidianotion** | 2.0.4 | Apparence du coffre ; aucun réglage propre à DotPlayer. |

## Propriétés des notes

| Propriété | Sert à |
|---|---|
| `title`, `date` | titre et date de dernière révision |
| `tags` | regroupement par thème (Dataview, panneau des tags) |
| `icon` | icône Iconize, par exemple `LiAudioWaveform` (nom Lucide en PascalCase préfixé de `Li`) |
| `sources` | fichiers de code que la note explique ; alimente le tableau « Quel fichier de code est expliqué où » |
| `aliases` | autre nom de la note (ex. « Référence ») |

Quand une note explique un nouveau fichier de code, ajouter ce fichier dans sa propriété `sources` : le tableau de bord se met à jour seul.

## Aperçu visuel

`apercu-visuel.html` est **généré** à partir du code : les points du titre viennent des glyphes de `src/dotmatrix.rs`, les couleurs des palettes de `src/theme.rs`. Après un changement de police ou de couleurs, le regénérer plutôt que de le modifier à la main. Le script de génération n'est pas dans le projet ; il suffit de demander à Claude de regénérer la page.

## Lecture hors d'Obsidian

Les liens sont des liens markdown relatifs, ils marchent aussi sur GitHub et dans VS Code. Les blocs Dataview y apparaissent comme du code, et les icônes comme une simple propriété : l'[index](INDEX.md) reste la porte d'entrée statique.

Related: [Documentation DotPlayer](INDEX.md), [Tableau de bord](tableau-de-bord.md), [Interface](interface.md)
