---
title: YouTube
date: 2026-12-18
tags: [oto-player, youtube, yt-dlp]
icon: LiYoutube
sources: [src/youtube.rs, src/pipe_stream.rs]
---

# YouTube

Tout passe par l'exécutable `yt-dlp`, cherché d'abord à côté de `dotplayer.exe`, sinon dans le `PATH`. Il est lancé sans fenêtre console (`CREATE_NO_WINDOW`), avec `--ignore-config --no-warnings`.

## Recherche et playlists

- Recherche : `yt-dlp --flat-playlist --dump-json "ytsearch20:<requête>"`, une ligne JSON par résultat (id, titre, chaîne, durée).
- URL collée (vidéo ou playlist) : `yt-dlp --flat-playlist --dump-json <url>`. Les entrées qui ne sont pas des vidéos YouTube (chaînes imbriquées) sont ignorées.
- Une URL passée en argument ou glissée sur la fenêtre est traitée de la même façon par le thread scanner.

Les morceaux YouTube sont stockés dans la file comme `Source::YouTube(id)`. L'URL du flux n'est résolue qu'au moment de jouer, car elle expire.

## Lecture : yt-dlp télécharge lui-même

Les URL `googlevideo.com` renvoyées par yt-dlp donnent **403 à tout autre client**, curl compris, en IPv4 comme en IPv6, avec ou sans en-têtes. Elles sont liées à la session de yt-dlp. On ne télécharge donc pas soi-même : yt-dlp écrit l'audio sur sa sortie standard, et `PipeStream` (`src/pipe_stream.rs`) le rend lisible et déplaçable.

Commande, en un seul appel :

```
yt-dlp [--no-js-runtimes] -f "bestaudio[acodec=opus]/bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/18" --no-playlist
       --print-to-file "%(filesize)s|%(duration)s|%(ext)s" <tmp>\dotplayer\<id>.meta --no-simulate
       -o - --quiet --no-progress --no-part https://www.youtube.com/watch?v=<id>
```

- **Format** : Opus en WebM (format 251, ≈ 130–160 kbit/s) en priorité, sinon m4a/AAC (format 140). Le conteneur réel (`%(ext)s`) est lu dans le fichier de métadonnées et sert d'indice au décodeur. La variable `DOTPLAYER_YT_FORMAT` remplace le sélecteur pour les tests.
- **Taille et durée** : écrites par `--print-to-file` avant le téléchargement, puis lues dès que les 256 premiers Ko sont arrivés. La taille sert à `SeekFrom::End` et à réserver d'un coup la mémoire du tampon, pour éviter les réallocations pendant la lecture.
- **PipeStream** : un thread lit stdout par blocs de 64 Ko et les garde en mémoire, environ 7 Mo pour un morceau de 7 min. Une lecture au-delà de ce qui est reçu attend. Le processus est tué quand le flux est libéré, par exemple au changement de morceau.

## Mise à jour de yt-dlp

YouTube change souvent, et un yt-dlp périmé est la première cause de panne. Oto Player lance `yt-dlp -U` au démarrage si la dernière vérification date de plus de 7 jours (`ytdlp_checked` dans l'état sauvegardé). Le bouton METTRE À JOUR de l'onglet SYSTÈME fait la même chose à la demande ; le résultat (« À JOUR », « MIS À JOUR : version » ou l'erreur) s'affiche à côté.

## Rapidité : d'abord sans Deno

Avec Deno présent, yt-dlp lance son solveur de défis JavaScript, ce qui ajoute environ 5 s. Oto Player tente d'abord `--no-js-runtimes` (client « visionos », environ 3 s avant le premier son), et seulement en cas d'échec refait l'appel avec Deno. Le diagnostic `DOTPLAYER_DEBUG=1 dotplayer --probe <id>` montre la méthode utilisée et les temps.

Temps mesurés le 2026-12-18 :

| Version | Premier son |
|---|---|
| URL directe + client HTTP maison | jamais (403) |
| Extraction puis 2ᵉ appel yt-dlp | ≈ 10–13 s |
| Un seul appel, sondage complet | ≈ 10,7 s |
| Un seul appel, sans Deno, sondage non seekable | **≈ 3 s** |

Related: [Moteur audio](moteur-audio.md), [Journal des problèmes résolus](journal-des-problemes.md), [Limites et pistes](limites-et-pistes.md)
