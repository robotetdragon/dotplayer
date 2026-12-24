---
title: Interface
date: 2026-12-18
tags: [dotplayer, ui, design, egui]
icon: LiPalette
sources: [src/app.rs, src/app/bobines.rs, src/app/visu.rs, src/app/icones.rs, src/liste.rs, src/theme.rs, src/dotmatrix.rs, src/hotkeys.rs]
---

# Interface

## Direction visuelle

Un « appareil » plutôt qu'une fenêtre d'application. Le code et les visuels sont originaux.

| Thème | Boîtier | Accent | Écran |
|---|---|---|---|
| **CLAIR** (par défaut) | gris `#E9E9E6`, touches blanches avec ombre portée, coins arrondis | orange `#FF4F00` | noir, points blancs |
| **SOMBRE** | noir, touches arrondies cerclées d'un trait fin | rouge `#D71921` | noir, points blancs |
| **PHOSPHORE** (sombre) | ardoise `#1B211E`, touches arrondies cerclées d'un trait fin | vert `#3DDC84` | noir, points vert phosphore `#8CFFAE` |

La **couleur d'accent** peut remplacer celle du thème (onglet SYSTÈME) : 7 teintes proposées. Le texte posé sur l'accent passe en noir quand l'accent est clair. Thème et accent sont sauvegardés (`theme`, `accent`).

Polices chargées depuis `C:\Windows\Fonts` :
- Bahnschrift (proche du DIN) pour le texte ;
- Consolas pour les étiquettes en capitales ;
- repli Segoe UI Symbol et Microsoft YaHei pour les titres en japonais, chinois ou coréen.

## Design system

DotPlayer et DotReader partagent les mêmes gris, mesures et icônes ; chacun garde son accent. Les valeurs sont dans `src/theme.rs` : `corps` (tailles de texte), `rond` (arrondis) et `TRAIT` (épaisseur des icônes). Leur référence est Dot, le design system : ses sources sont dans le dossier voisin `../design-system`, et sa page `apercu-visuel.html` montre tout. Après un changement, la refaire avec `python ../design-system/page.py`.

| Jeton | Valeurs |
|---|---|
| `corps` | ETIQUETTE 11, NOTE 12, COURANT 14 |
| `rond` | PETIT 6, MOYEN 9, TOUCHE 12, PANNEAU 14 |
| `TRAIT` | 1,6 px, bouts droits |

- L'accent vif colore les touches et les repères. Pour écrire sur le boîtier, prendre `accent_texte`, que `palette` calcule parce que l'accent peut changer.
- Tout texte garde un contraste d'au moins 4,5 avec le boîtier, vérifié par le test `contrastes` pour chaque thème et chaque accent proposé.

## Structure de la fenêtre

Fenêtre sans bordure système, 440 × 780 px par défaut, 360 × 560 au minimum. On l'agrandit par la poignée en bas à droite, ou en saisissant son bord gauche ou droit. De haut en bas :

1. **Barre de titre** maison : point d'accent, « DOTPLAYER », boutons réduire et fermer. On la saisit pour déplacer la fenêtre.
2. **Écran dot-matrix** :
   - ligne d'état : PLAY/PAUSE/LOAD, position dans la file, source LOC/YT, indicateurs RND, RPT ou RP1 ;
   - titre défilant en gros points sur une grille de points éteints ;
   - artiste et album, ou message temporaire ; pendant la lecture d'un dossier, « LECTURE DU DOSSIER · 14/58 » ;
   - visualiseur de 8 rangées, quatre modes ; **un clic sur l'écran** passe au suivant (le clic est retenu 320 ms pour ne pas gêner le double-clic), et le choix est mémorisé :
     - spectre en points, sommet de chaque colonne en couleur d'accent ;
     - oscilloscope : forme d'onde en trait continu (512 derniers échantillons, calés sur un passage à zéro montant pour une courbe stable) ;
     - spectre en traits fins, avec des crêtes en couleur d'accent qui tiennent puis retombent ;
     - **bobines** de magnétophone, en vectoriel (`src/app/bobines.rs`) : flasques en métal percés de trois fenêtres, la bande brune visible au travers, un repère d'accent sur un rayon. La bande quitte la bobine de gauche, passe sur deux galets devant la tête de lecture et s'enroule à droite, au fil de la cassette en cours (la part déjà jouée de son dossier). Elles tournent en lecture, la plus pleine moins vite, et s'arrêtent en pause. Elles sont en gros plan : environ 300 px de diamètre dans la fenêtre par défaut, plus grandes que l'écran, dont le cadre les coupe à gauche, à droite et en bas, avec un espace d'une quarantaine de pixels entre elles pour la tête de lecture. Les temps sont posés dessus, sur un fond noir, et le volume n'est plus écrit (la molette le montre). Elles grandissent avec la fenêtre, tant qu'il reste la place des touches et de trois lignes de file. Ce mode remplace la ligne artiste · album ; un message temporaire s'affiche par-dessus. Le mini-lecteur montre le spectre à la place ;
   - temps écoulé et temps restant, volume.
3. **Barre de progression** en points ; un clic ou un glissement fait avancer dans le morceau.
4. **Touches** : précédent, lecture/pause (couleur d'accent), suivant, aléatoire (points dispersés) et répétition (boucle ouverte, flèches aux coins ; un « 1 » au centre pour répéter le morceau) : boutons plats sans touche, icône atténuée quand le mode est coupé, LED à droite, léger fond et info-bulle au survol, et la **molette de volume**. La molette se règle en la glissant ou à la roulette ; un double-clic la remet à 80 %.
5. **Onglets** FILE / YOUTUBE / SYSTÈME, puis la liste, et la poignée de redimensionnement en bas à droite.

## La file en cassettes

Dès que la file contient au moins deux dossiers, chaque dossier devient une **cassette** ([maquette](maquettes/maquette-cassettes.html)) :

- **repliée** : une ligne avec le nom, l'artiste, le nombre de pistes, la durée et ▶, qui la lance depuis le début ;
- **ouverte** : une étiquette discrète (un fin trait d'accent à gauche, le nom en capitales) suivie de ses pistes, numérotées dans la cassette ;
- la cassette en cours est ouverte d'office, les autres repliées. Un clic ouvre ou replie. Quand la lecture passe à une autre cassette, chacune reprend son état par défaut ;
- clic droit : LIRE, AFFICHER DANS L'EXPLORATEUR, RETIRER LA CASSETTE.

Le nom vient du tag album, sinon du dossier. Un dossier au nom générique (« CD1 », « Disc 2 », « Disque A »…) prend celui de son parent devant : « Live 1998 — cd1 ». Deux cassettes du même album ajoutent le nom de leur dossier. Les pistes YouTube restent de simples lignes, et une file d'un seul dossier garde la liste simple.

Un gros dossier arrive par morceaux : le premier sous-dossier est lu seul et la lecture commence aussitôt, les suivants s'ajoutent par lots d'environ 64 fichiers, tags lus sur 8 fils ([Architecture](architecture.md)).

Le titre passe en police normale quand moins de 60 % de ses caractères existent dans la police dot-matrix (titres non latins). Les accents sont convertis (é → E).

## Police dot-matrix

`src/dotmatrix.rs` : glyphes 5×7 codés à la main pour A–Z, 0–9 et la ponctuation courante. Le texte défilant avance d'un point à la fois, pour rester calé sur la grille, et marque une pause au début.

## Commandes de l'onglet SYSTÈME

Dessinées dans `src/app/commandes.rs`, d'après Dot, le design system.

| Commande | Réglages | Gestes |
|---|---|---|
| Sélecteur rotatif | thème, langue | clic : choix suivant ; glisser ; flèches |
| Molette | volume des clics, de 0 (coupés) à 100 % | glisser ; double-clic : 60 % ; flèches |
| Curseur | couleur d'accent : le premier cran suit le thème | glisser ; clic sur une couleur ; flèches |
| Interrupteur | menu clic droit, fermeture dans la zone de notification, nouvelles versions | clic sur la ligne |

- Les flèches agissent sur la commande choisie avec Tab. Sinon, elles gardent leur rôle dans la fenêtre.
- La molette de la souris fait défiler l'onglet et ne tourne aucun réglage.
- Il n'y a plus de couleur libre. Celle d'une ancienne version est gardée, et le curseur se pose sur la couleur la plus proche.
- Les clics sont calculés (`src/son.rs`, les mêmes que dans DotReader) et joués par la sortie audio de la musique (`Player::clic`), sans dépendre du volume du lecteur ni bouger les visualiseurs. Le réglage est gardé (`volume_sons`).
- Pendant un essai (`DOTPLAYER_ESSAI`), les sons sont écrits dans la console au lieu d'être joués.

## Mini-lecteur

Petite fenêtre (340 × 200) **toujours au premier plan** : l'écran à points réduit (titre, visualiseur sur 3 rangées, temps ; le volume n'est affiché que s'il tient entre les deux temps) et les touches précédent, lecture, suivant. On l'ouvre par un double-clic sur l'écran, par le bouton ▭ de la barre de titre ou par le raccourci global Ctrl+Alt+M. On le déplace par la zone pointillée et on revient au lecteur complet par un double-clic sur l'écran ou par le bouton carré. La taille du lecteur complet est restaurée, et le mode est mémorisé d'un lancement à l'autre.

## Raccourcis globaux

Actifs même quand DotPlayer est en arrière-plan (`RegisterHotKey`, module `src/hotkeys.rs`). Ils se règlent dans l'onglet SYSTÈME : clic sur la combinaison, puis appui sur la nouvelle (Ctrl ou Alt obligatoire, Échap annule). Une combinaison déjà prise par un autre programme est signalée.

| Défaut | Action |
|---|---|
| Ctrl + Alt + Espace | lecture / pause |
| Ctrl + Alt + → / ← | suivant / précédent |
| Ctrl + Alt + ↑ / ↓ | volume |
| Ctrl + Alt + M | mini-lecteur |
| Ctrl + Alt + P | afficher / cacher la fenêtre |

## Raccourcis de la fenêtre

| Touche | Action |
|---|---|
| Espace | lecture / pause |
| ← / → | −5 s / +5 s |
| Ctrl + ← / → | morceau précédent / suivant |
| ↑ / ↓ | volume |
| Ctrl + O | ouvrir un dossier |

Le glisser-déposer de dossiers, de fichiers ou d'URL est accepté sur toute la fenêtre : **déposer remplace la file**, **Ctrl + déposer l'ajoute à la fin**. L'écran de survol indique REMPLACER ou AJOUTER selon Ctrl. L'état de Ctrl est lu directement auprès de Windows (`GetAsyncKeyState`), car pendant un glisser depuis l'Explorateur la fenêtre n'a pas le focus clavier. Un menu contextuel sur chaque morceau propose Lire, Lire ensuite, Afficher dans l'Explorateur ou Ouvrir sur YouTube, et Retirer.

Au survol d'un morceau de la file, deux boutons apparaissent à gauche de la durée : une **poignée** (six points) qu'on glisse pour déplacer le morceau, avec un trait de couleur d'accent qui montre où il sera inséré et un défilement automatique près des bords de la liste, et un **✕** qui le retire. Le morceau en cours reste le même après un déplacement (`Act::Move`).

## Mise en page : règles apprises

- Menus contextuels (`menu_item`) : entrées de 38 px de haut et au moins 240 px de large, texte mono 12 px, point d'accent au survol.
- Le bloc aléatoire/répétition et volume est calé sur le bord droit de l'écran.
- Coins de fenêtre arrondis par Windows 11 (`DwmSetWindowAttribute`, `DWMWCP_ROUND`, dans `taskbar::set_round_corners`), sans effet sur Windows 10.
- Champ de recherche et bouton GO : on place GO à droite (`right_to_left`), puis le champ avec `add_sized` sur la largeur restante. Sinon le contenu déborde et élargit tout le panneau.
- Les « + » des résultats YouTube sont alignés sur le bord droit des lignes. Dans les onglets YOUTUBE et SYSTÈME, `PLACE_BARRE` garde 16 px à droite pour la barre de défilement.
- Texte des chips, onglets et touches : `caps_text` le centre à l'œil. `Align2::CENTER_CENTER` centre la ligne entière, jambages compris, ce qui place les capitales trop haut ; on décale de 12 % de la taille de police.

## Langues

Français, anglais, espagnol, allemand. Au premier lancement, DotPlayer prend la langue de Windows, ou l'anglais s'il ne la connaît pas. Le choix fait dans l'onglet SYSTÈME est gardé (`langue`).

- Le texte français sert de clé : `tr("VIDER")`, ou `f!("{} PISTES", n)` quand il contient une valeur.
- `src/textes.rs` donne les quatre versions de chaque texte. Un test échoue si un texte n'y est pas.
- Le menu clic droit suit la langue de Windows, pas le réglage de l'appli : la DLL ne lit pas les réglages. Le menu classique la prend au moment de l'installation.
- Pour une langue de plus : une colonne dans `textes.rs`, une ligne dans `Langue`, et les deux textes de `shellext/src/lib.rs`.

Related: [Architecture](architecture.md), [Intégration Windows](integration-windows.md)
