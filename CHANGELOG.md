# Changelog

Toutes les évolutions notables d'Oto Player, appelé DotPlayer jusqu'à la 0.5.0. Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/), versions selon [SemVer](https://semver.org/lang/fr/).

## [0.6.0] - 2026-12-26

### Modifié
- DotPlayer s'appelle maintenant Oto Player. La file, les réglages et la mise à jour en un clic ne changent pas.
- Onglet SYSTÈME : le thème et la langue se choisissent avec des curseurs. La molette de la souris règle la commande survolée.

### Retiré
- Le choix de la couleur d'accent : elle suit toujours le thème.

## [0.5.0] - 2026-12-24

### Ajouté
- Petits clics quand on tourne, glisse ou bascule une commande de l'onglet SYSTÈME. Leur volume se règle avec la molette CLICS, jusqu'à les couper.

### Modifié
- Onglet SYSTÈME : le thème et la langue se choisissent avec des sélecteurs rotatifs, la couleur d'accent avec un curseur, et les réglages oui / non avec des interrupteurs.
- Icônes et arrondis alignés sur Dot, le design system : les traits ont de nouveau des bouts droits.

### Retiré
- Le choix d'une couleur d'accent libre. Une couleur déjà choisie reste en place jusqu'au prochain changement.

## [0.4.0] - 2026-12-22

### Ajouté
- « Quitter DotPlayer » au clic droit de l'icône dans la barre des tâches, pour fermer vraiment l'appli. « Fermer la fenêtre » la range toujours dans la zone de notification. L'option `--quit` fait la même chose.

### Modifié
- Design system commun avec DotReader : mêmes tailles de texte, arrondis et icônes, redessinées avec des bouts ronds. Les petits textes sont un peu plus grands, les textes secondaires et le titre en cours plus contrastés. Sur l'orange du thème CLAIR, le texte passe en noir.
- Les touches ont la même forme dans les trois thèmes : carrées aux coins arrondis.
- Les bobines passent en gros plan : trois fois plus grandes, coupées par le cadre de l'écran, elles grandissent avec la fenêtre. La bande est plus claire, et on la voit passer d'une bobine à l'autre devant la tête de lecture.
- Lecture aléatoire : une piste ne revient pas tant que toutes n'ont pas été jouées.
- DotPlayer se redessine moins souvent quand sa fenêtre est réduite ou dans la zone de notification.

### Corrigé
- La barre de défilement passait sur les valeurs de l'onglet SYSTÈME et sur les « + » des résultats YouTube.
- La file était perdue à la première ouverture après une mise à jour depuis la 0.3.1 ou une version plus ancienne.
- Sans numéro de piste dans les tags, « 10 » passait avant « 2 » ; de même pour les dossiers « CD10 » et « CD2 ».
- En lecture aléatoire, « précédent » sautait au début de la file s'il n'y avait rien avant, et pouvait se tromper de piste après un ajout ou un déplacement.

## [0.3.2] - 2026-12-21

### Ajouté
- La file en cassettes : chaque dossier devient une cassette, ouverte quand elle joue, repliée sinon, avec ▶ pour la lancer et un clic droit pour la retirer.
- Un quatrième visualiseur : deux bobines de magnétophone qui tournent, la bande passant de l'une à l'autre au fil de la cassette.
- La fenêtre s'agrandit aussi en saisissant son bord gauche ou droit.

### Modifié
- Un gros dossier se joue tout de suite : le premier sous-dossier part seul, les autres arrivent au fur et à mesure, et l'écran indique où en est la lecture du dossier. Les tags sont lus sur plusieurs fils.
- La file n'est plus réécrite toutes les 15 secondes, seulement quand elle change.

### Corrigé
- DotPlayer plantait à la lecture d'un fichier échantillonné sous 30 kHz (22 kHz par exemple) : le spectre débordait.

### Retiré
- « Ajouter à la file DotPlayer » du menu clic droit de l'Explorateur. Seul « Lire avec DotPlayer » reste, directement dans le menu de Windows 11. L'option `--enqueue` et Ctrl + glisser-déposer ajoutent toujours à la file.

## [0.3.1] - 2026-12-20

Aucune nouveauté : cette version sert à essayer la mise à jour en un clic.

## [0.3.0] - 2026-12-20

### Ajouté
- DotPlayer parle français, anglais, espagnol et allemand. Il suit la langue de Windows ; on en change dans l'onglet SYSTÈME.
- Mise à jour en un clic : une nouvelle version s'annonce en haut de la fenêtre, se télécharge, s'installe et rouvre DotPlayer. L'onglet SYSTÈME permet de ne plus la chercher.
- Le numéro de version est affiché à côté du nom.

### Modifié
- Les deux premiers thèmes s'appellent maintenant CLAIR et SOMBRE. Leur apparence ne change pas, et le thème choisi est gardé.

## [0.2.6] - 2026-12-18

### Ajouté
- Au survol d'un morceau de la file : une poignée pour le déplacer par glisser-déposer, avec un repère d'insertion et un défilement automatique près des bords, et un bouton ✕ pour le retirer.
- Licence MIT.

## [0.2.5] - 2026-12-18

### Ajouté
- Deux nouvelles visualisations sur l'écran : un oscilloscope en trait continu et un spectre en traits fins avec des crêtes. Un clic sur l'écran passe de l'une à l'autre, et le choix est mémorisé.

### Corrigé
- Mini-lecteur : « VOL » chevauchait le temps restant ; il n'est plus affiché quand la place manque.

## [0.2.4] - 2026-12-18

### Modifié
- Nouvelle icône d'application : écran noir et gros point orange, plus lisible sur une barre des tâches claire.

## [0.2.3] - 2026-12-18

### Modifié
- Boutons aléatoire et répétition plats, réduits à une icône et une LED ; icône aléatoire en points dispersés.
- Menus contextuels agrandis (entrées plus hautes et plus larges, point d'accent au survol).

### Corrigé
- Icône « répéter le morceau » : le « 1 » chevauchait les flèches.

## [0.2.2] - 2026-12-18

### Modifié
- Coins de fenêtre arrondis sous Windows 11.
- Boutons aléatoire et répétition : icônes au lieu des libellés RND et RPT, avec info-bulle.

## [0.2.1] - 2026-12-18

### Corrigé
- Le raccourci du menu Démarrer installé par le MSI n'avait pas d'icône.

## [0.2.0] - 2026-12-18

### Ajouté
- Installateur MSI signé (WiX) : installation dans Program Files, approbation du certificat, menus clic droit sans mode développeur, désinstallation propre.
- Lecture de l'Opus (fichiers et YouTube), décodé par rusty-opus ; YouTube privilégie désormais l'Opus.
- Mise à jour automatique hebdomadaire de yt-dlp, et bouton de mise à jour manuelle.
- Raccourcis globaux configurables (lecture, suivant, précédent, volume, mini-lecteur, afficher ou cacher).
- Troisième thème, PHOSPHORE, et couleur d'accent personnalisable.
- Mini-lecteur toujours au premier plan (double-clic sur l'écran ou Ctrl+Alt+M).
- Glisser-déposer : déposer remplace la file, Ctrl + déposer l'ajoute.
- Option `--dev` : instance de test indépendante.

### Corrigé
- Fenêtre rouverte minuscule en haut à gauche après une fermeture réduite.
- Texte des chips, onglets et touches décentré vers le haut.

## [0.1.0] - 2026-12-18

### Ajouté
- Lecteur de fichiers locaux (MP3, FLAC, WAV, OGG, M4A/AAC, ALAC, AIFF…) avec tags et scan récursif des dossiers.
- Streaming YouTube par yt-dlp : recherche, vidéos et playlists.
- Interface « appareil » à écran dot-matrix, thèmes CLAIR et SOMBRE.
- Menu clic droit « Lire avec DotPlayer » et « Ajouter à la file DotPlayer », dans le menu classique et dans le menu principal de Windows 11 (deux entrées directes, sans sous-menu).
- Instance unique, touches média et panneau média de Windows (SMTC).
- Boutons précédent, lecture et suivant sous la miniature de la barre des tâches.
- Icône dans la zone de notification ; fermer la fenêtre l'y envoie sans couper la musique.

### Corrigé
- Lecture YouTube qui échouait, puis grésillements sur YouTube.
- Coins noirs autour de l'icône dans la barre des tâches.

[0.2.6]: https://github.com/robotetdragon/dotplayer/releases/tag/v0.2.6
