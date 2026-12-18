# DotPlayer

Lecteur de musique pour Windows, écrit en Rust : fichiers locaux et streaming YouTube, interface « appareil » à écran dot-matrix (inspirée de Teenage Engineering et de l'esthétique Nothing), et intégration poussée à Windows.

Documentation complète (architecture, audio, YouTube, intégration Windows, problèmes résolus) : [docs/INDEX.md](docs/INDEX.md). Le dossier du projet s'ouvre aussi comme coffre Obsidian.

## Fonctions

- **Formats** : MP3, FLAC, WAV, OGG, Opus, M4A/AAC, ALAC, AIFF, WebM…
- **YouTube** : recherche, URL de vidéo ou de playlist ; lecture par [yt-dlp](https://github.com/yt-dlp/yt-dlp), mis à jour automatiquement chaque semaine.
- **Clic droit dans l'Explorateur** : « Lire avec DotPlayer » et « Ajouter à la file DotPlayer » sur les dossiers et fichiers audio, dans le menu principal de Windows 11 et dans « Afficher plus d'options ».
- **Windows** : touches média et panneau média (SMTC), boutons sous la miniature de la barre des tâches, icône dans la zone de notification, raccourcis globaux configurables.
- **Interface** : trois thèmes (TE, NOTHING, PHOSPHORE) et couleur d'accent libre, mini-lecteur toujours au premier plan, trois visualisations (clic sur l'écran), file réordonnable par glisser-déposer.
- **Glisser-déposer** : déposer remplace la file, Ctrl + déposer l'ajoute.

## Installer

Construire l'installateur MSI signé avec `packaging\build-msi.ps1` (outils décrits dans [Compilation et installation](docs/compilation-et-installation.md)), puis l'ouvrir. Il installe DotPlayer dans `C:\Program Files\DotPlayer` et ajoute les menus clic droit, sans mode développeur.

Pour YouTube, installer yt-dlp : `winget install yt-dlp.yt-dlp`.

## Compiler

Toolchain Rust `stable-x86_64-pc-windows-gnu` et MinGW-w64 (WinLibs) dans le PATH :

```powershell
cargo build --release
cd shellext; cargo build --release
```

Le premier produit `dotplayer.exe`, le second `dotplayer_shell.dll` (menu clic droit de Windows 11).

## Raccourcis

`Espace` lecture/pause, `←/→` ±5 s, `Ctrl+←/→` piste précédente/suivante, `↑/↓` volume. Raccourcis globaux par défaut : `Ctrl+Alt+Espace`, `Ctrl+Alt+←/→`, `Ctrl+Alt+↑/↓`, `Ctrl+Alt+M` (mini-lecteur), `Ctrl+Alt+P` (afficher/cacher).
