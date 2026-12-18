---
title: Tableau de bord
date: 2026-12-18
tags: [dotplayer, index, dataview]
icon: LiLayoutDashboard
---

# Tableau de bord

Vues générées par **Dataview** à partir des propriétés des notes (`tags`, `sources`, `date`). Elles se mettent à jour d'elles-mêmes quand une note change. Sur GitHub ou dans VS Code, ces blocs s'affichent comme du code ; l'[index](INDEX.md) reste la version statique.

## Toutes les notes

```dataview
TABLE WITHOUT ID file.link AS "Note", sources AS "Code couvert", date AS "Mise à jour"
FROM "docs"
WHERE file.name != "INDEX" AND file.name != "tableau-de-bord"
SORT file.name ASC
```

## Quel fichier de code est expliqué où

```dataview
TABLE WITHOUT ID key AS "Fichier", rows.file.link AS "Documenté dans"
FROM "docs"
FLATTEN sources AS source
GROUP BY source
SORT key ASC
```

## Par thème

```dataview
LIST rows.file.link
FROM "docs"
FLATTEN file.etags AS tag
WHERE tag != "#dotplayer"
GROUP BY tag
SORT key ASC
```

## Modifiées récemment

```dataview
TABLE WITHOUT ID file.link AS "Note", file.mtime AS "Modifiée"
FROM "docs"
SORT file.mtime DESC
LIMIT 5
```

Related: [Documentation DotPlayer](INDEX.md), [Le coffre Obsidian](coffre-obsidian.md)
