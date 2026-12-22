# DotPlayer

[![Licence MIT](https://img.shields.io/badge/licence-MIT-orange.svg)](LICENSE) [![Télécharger](https://img.shields.io/github/v/release/robotetdragon/dotplayer?label=t%C3%A9l%C3%A9charger&color=ff4f00)](https://github.com/robotetdragon/dotplayer/releases/latest)

Un lecteur de musique pour Windows qui ressemble à un appareil : écran à points, grosses touches et bobines de magnétophone. Il lit tes fichiers et YouTube, sans compte à créer. Écrit en Rust.

<p align="center"><img src="docs/images/themes.png" alt="DotPlayer dans ses trois thèmes, CLAIR, SOMBRE et PHOSPHORE, avec le visualiseur à bobines" width="900"></p>

<p align="center"><a href="https://github.com/robotetdragon/dotplayer/releases/latest"><b>⬇ Télécharger DotPlayer</b></a><br><sub>Windows 10 et 11, 64 bits · installateur MSI d'environ 5 Mo</sub></p>

> [!NOTE]
> Les captures montrent la version en préparation. Ce qui la sépare de la dernière version publiée est dans le [CHANGELOG](CHANGELOG.md), sous « Non publié ».

**Sommaire** : [Fonctions](#fonctions) · [Installer](#installer) · [Prise en main](#prise-en-main) · [Raccourcis](#raccourcis) · [Compiler](#compiler) · [Documentation](#documentation)

## Fonctions

**Écouter**
- MP3, FLAC, WAV, OGG, Opus, M4A/AAC, ALAC, AIFF, WebM…
- YouTube : recherche, adresse d'une vidéo ou d'une playlist, grâce à [yt-dlp](https://github.com/yt-dlp/yt-dlp), mis à jour chaque semaine.
- File en cassettes : chaque dossier devient une cassette à ouvrir, lancer ou retirer. Les morceaux se déplacent à la souris.

**Regarder**
- Trois thèmes (CLAIR, SOMBRE, PHOSPHORE) et une couleur d'accent libre.
- Quatre visualisations, dont deux bobines qui se vident et se remplissent au fil de la cassette.
- Un mini-lecteur toujours au premier plan.

**Dans Windows**
- « Lire avec DotPlayer » au clic droit sur un dossier ou un fichier audio, y compris dans le menu principal de Windows 11.
- Touches média, panneau média, boutons sous la miniature de la barre des tâches et icône dans la zone de notification.
- Raccourcis globaux à choisir soi-même.
- Mise à jour en un clic, avec vérification de la signature.
- Français, anglais, espagnol et allemand.

## Installer

1. Télécharge le fichier `.msi` de la [dernière version](https://github.com/robotetdragon/dotplayer/releases/latest) et ouvre-le.
2. Si Windows affiche « Windows a protégé votre ordinateur », clique sur **Informations complémentaires**, puis **Exécuter quand même** : l'installateur est signé par un certificat propre au projet, que Windows ne connaît pas.
3. Accepte la demande d'autorisation. DotPlayer s'installe dans `C:\Program Files\DotPlayer`.
4. Pour YouTube, installe aussi yt-dlp :

   ```powershell
   winget install yt-dlp.yt-dlp
   ```

> [!IMPORTANT]
> L'installateur ajoute le certificat `CN=DotPlayer` au magasin « Personnes autorisées » de l'ordinateur. C'est ce qui permet d'ajouter une entrée au menu de Windows 11 sans le mode développeur. La désinstallation (Paramètres → Applications) le retire.

## Prise en main

- **Lancer un dossier** : clic droit dessus, ou glisse-le dans la fenêtre. Déposer remplace la file ; avec `Ctrl`, le dossier s'ajoute à la fin.
- **Changer de visualisation** : clic sur l'écran noir. Double-clic pour passer au mini-lecteur.
- **Régler l'appli** : onglet SYSTÈME (thème, langue, couleur, raccourcis, menu clic droit).
- **Fermer** : ✕ range DotPlayer dans la zone de notification et la musique continue. Pour quitter vraiment, clic droit sur son icône, dans la zone de notification ou la barre des tâches, puis **Quitter**.

## Raccourcis

| Action | Dans la fenêtre | Partout dans Windows |
|---|---|---|
| Lecture / pause | `Espace` | `Ctrl+Alt+Espace` |
| Reculer / avancer de 5 s | `←` `→` | |
| Piste précédente / suivante | `Ctrl+←` `Ctrl+→` | `Ctrl+Alt+←` `Ctrl+Alt+→` |
| Volume | `↑` `↓` | `Ctrl+Alt+↑` `Ctrl+Alt+↓` |
| Ouvrir un dossier | `Ctrl+O` | |
| Mini-lecteur | | `Ctrl+Alt+M` |
| Afficher / cacher | | `Ctrl+Alt+P` |

Les raccourcis de droite se changent dans l'onglet SYSTÈME. Les options de la ligne de commande sont dans la [référence](docs/reference.md).

## Compiler

Il faut Rust (`stable-x86_64-pc-windows-gnu`) et MinGW-w64 (WinLibs) dans le PATH.

```powershell
cargo test
cargo build --release
```

Le menu de Windows 11 est une bibliothèque à part, à compiler de la même façon dans `shellext`. L'installateur se construit avec `packaging\build-msi.ps1`. Tout est détaillé dans [Compilation et installation](docs/compilation-et-installation.md).

Pour essayer une version sans toucher à celle qui est installée, `dotplayer.exe --dev` ouvre une instance séparée, avec sa propre file et ses propres réglages.

## Documentation

| Dossier | Contenu |
|---|---|
| `src/` | le lecteur |
| `shellext/` | l'entrée du menu clic droit de Windows 11 |
| `packaging/` | la construction et l'essai de l'installateur |
| `docs/` | la documentation, qui s'ouvre aussi comme coffre Obsidian |

Pour commencer : [l'index](docs/INDEX.md), [l'architecture](docs/architecture.md), puis le [journal des problèmes résolus](docs/journal-des-problemes.md) avant de simplifier un contournement.

## Licence

DotPlayer est un logiciel libre sous [licence MIT](LICENSE). Son historique est dans le [CHANGELOG](CHANGELOG.md).
