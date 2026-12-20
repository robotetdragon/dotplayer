# DotPlayer

[![Licence MIT](https://img.shields.io/badge/licence-MIT-orange.svg)](LICENSE) [![Télécharger](https://img.shields.io/github/v/release/robotetdragon/dotplayer?label=t%C3%A9l%C3%A9charger&color=ff4f00)](https://github.com/robotetdragon/dotplayer/releases/latest)

Lecteur de musique pour Windows, écrit en Rust : fichiers locaux et streaming YouTube, interface « appareil » à écran dot-matrix, et intégration poussée à Windows.

<p align="center"><a href="https://github.com/robotetdragon/dotplayer/releases/download/v0.3.1/DotPlayer-0.3.1.msi"><b>⬇ Télécharger l'installateur — DotPlayer 0.3.1 (MSI, 4,5 Mo)</b></a><br><sub>Windows 10 / 11 64 bits · <a href="https://github.com/robotetdragon/dotplayer/releases">toutes les versions</a></sub></p>

<p align="center"><img src="docs/images/dotplayer.png" alt="DotPlayer : écran dot-matrix, touches et file de lecture" width="360"></p>

Documentation complète (architecture, audio, YouTube, intégration Windows, problèmes résolus) : [docs/INDEX.md](docs/INDEX.md). Le dossier du projet s'ouvre aussi comme coffre Obsidian.

## Fonctions

- **Formats** : MP3, FLAC, WAV, OGG, Opus, M4A/AAC, ALAC, AIFF, WebM…
- **YouTube** : recherche, URL de vidéo ou de playlist ; lecture par [yt-dlp](https://github.com/yt-dlp/yt-dlp), mis à jour automatiquement chaque semaine.
- **Clic droit dans l'Explorateur** : « Lire avec DotPlayer » et « Ajouter à la file DotPlayer » sur les dossiers et fichiers audio, dans le menu principal de Windows 11 et dans « Afficher plus d'options ».
- **Windows** : touches média et panneau média (SMTC), boutons sous la miniature de la barre des tâches, icône dans la zone de notification, raccourcis globaux configurables.
- **Langues** : français, anglais, espagnol et allemand. DotPlayer suit la langue de Windows, et l'onglet SYSTÈME permet d'en changer.
- **Mise à jour en un clic** : une nouvelle version s'annonce en haut de la fenêtre, et son installateur n'est lancé que si sa signature est la bonne.
- **Interface** : trois thèmes (CLAIR, SOMBRE, PHOSPHORE) et couleur d'accent libre, mini-lecteur toujours au premier plan, trois visualisations (clic sur l'écran), file réordonnable par glisser-déposer.
- **Glisser-déposer** : déposer remplace la file, Ctrl + déposer l'ajoute.

## Télécharger et installer

Windows 10 ou 11, 64 bits.

1. Télécharge l'installateur : **[DotPlayer-0.3.1.msi](https://github.com/robotetdragon/dotplayer/releases/download/v0.3.1/DotPlayer-0.3.1.msi)** (ou la [dernière version](https://github.com/robotetdragon/dotplayer/releases/latest)).
2. Ouvre-le. Le MSI est signé par un certificat auto-signé (`CN=DotPlayer`) : Windows SmartScreen peut afficher « Windows a protégé votre ordinateur » ; clique sur **Informations complémentaires** puis **Exécuter quand même**.
3. Accepte la demande d'autorisation : DotPlayer s'installe dans `C:\Program Files\DotPlayer`, avec un raccourci dans le menu Démarrer et les entrées du clic droit.

> [!NOTE]
> L'installateur ajoute le certificat `CN=DotPlayer` au magasin « Personnes autorisées » de l'ordinateur ; c'est ce qui permet d'installer les entrées du menu Windows 11 sans le mode développeur. La désinstallation (Paramètres → Applications) le retire.

Pour YouTube, installer yt-dlp : `winget install yt-dlp.yt-dlp`.

Pour construire soi-même l'installateur : `packaging\build-msi.ps1` (outils décrits dans [Compilation et installation](docs/compilation-et-installation.md)).

## Compiler

Toolchain Rust `stable-x86_64-pc-windows-gnu` et MinGW-w64 (WinLibs) dans le PATH :

```powershell
cargo build --release
cd shellext; cargo build --release
```

Le premier produit `dotplayer.exe`, le second `dotplayer_shell.dll` (menu clic droit de Windows 11).

## Raccourcis

`Espace` lecture/pause, `←/→` ±5 s, `Ctrl+←/→` piste précédente/suivante, `↑/↓` volume. Raccourcis globaux par défaut : `Ctrl+Alt+Espace`, `Ctrl+Alt+←/→`, `Ctrl+Alt+↑/↓`, `Ctrl+Alt+M` (mini-lecteur), `Ctrl+Alt+P` (afficher/cacher).

## Historique et licence

Les évolutions sont listées dans le [CHANGELOG](CHANGELOG.md). DotPlayer est un logiciel libre sous [licence MIT](LICENSE).
