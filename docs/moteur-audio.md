---
title: Moteur audio
date: 2026-12-18
tags: [oto-player, audio, rodio, symphonia]
icon: LiAudioWaveform
sources: [src/player.rs, src/decoder.rs]
---

# Moteur audio

## Pile

- **Sortie** : rodio 0.20 (`OutputStream` + un `Sink` par morceau), via cpal et WASAPI.
- **Décodage** : symphonia 0.5 appelé directement (`src/decoder.rs`), pas le `Decoder` de rodio.
- **Formats** : tout ce que symphonia sait décoder (mp3, flac, wav, ogg/vorbis, m4a/aac, alac, aiff, caf, mka), plus l'**Opus** (`.opus`, `.webm`, YouTube).
- **Opus** : symphonia 0.5 sait extraire l'Opus de l'Ogg et du WebM mais pas le décoder. Les paquets passent donc par **rusty-opus** (pur Rust, sans dépendance). Comparé à ffmpeg sur un flux YouTube : 62 dB de rapport signal/écart, soit des différences d'arrondi, et 60 s décodées en 0,27 s. `opus-decoder`, essayé aussi, était plus lent que le temps réel. Le pré-saut de l'en-tête (`OpusHead`) est retiré au début, et 20 ms sont jetées après chaque saut, le temps que le décodeur se stabilise.

## Pourquoi un décodeur maison

Le `Decoder` de rodio 0.20 fait un seek à l'ouverture et **panique** (`unreachable!`) si ce seek échoue. C'est le cas des m4a fragmentés (DASH) servis par YouTube. `AudioDecoder` :

- sonde le format avec un indice d'extension ;
- décode un premier paquet dès la construction pour connaître la fréquence et le nombre de canaux réels ;
- ignore jusqu'à 20 erreurs de décodage consécutives (paquet abîmé) avant d'abandonner ;
- implémente `try_seek` par `SeekMode::Accurate`, puis réinitialise le décodeur.

Le chargement est en plus enveloppé dans `catch_unwind` : une panique dans une bibliothèque devient un message d'erreur, au lieu d'un écran bloqué sur « LOAD ».

## Règle critique : `current_frame_len() == None`

`AudioDecoder::current_frame_len` renvoie `None`, ce qui signifie « format constant jusqu'à la fin ». Renvoyer la taille du paquet courant force rodio (`UniformSourceIterator`) à recréer son rééchantillonneur à chaque paquet. Quand la carte son tourne à 48 kHz et la source à 44,1 kHz, ça produit un grésillement permanent. Mesure : 94 % des échantillons faux avant, identiques à la référence après. Voir le [journal](journal-des-problemes.md#grésillement-sur-youtube).

## Flux progressif (YouTube)

Pour une source en cours de téléchargement, `AudioDecoder::new(…, progressive = true)` déclare le flux **non seekable pendant le sondage**, puis seekable. Sinon symphonia parcourt tout le m4a fragmenté pour en lister les segments, et doit donc attendre la fin du téléchargement avant de jouer. Une fois le flux déclaré seekable, l'avance et le retour fonctionnent, testés à 60 s puis 10 s.

## Visualiseur

`Tap` enveloppe le décodeur. Il moyenne les canaux et pousse les échantillons mono dans un anneau de 2048 valeurs, par paquets de 256, avec `try_lock` : le thread audio n'attend jamais. Côté UI, `Spectrum` fait une FFT de 1024 points (fenêtre de Hann, rustfft) et répartit le résultat en 24 bandes logarithmiques de 45 Hz à 15 kHz. Il compense l'aigu d'environ 0,6 dB par bande, puis lisse avec une montée rapide et une descente lente. Chaque bande a aussi une **crête** qui tient puis retombe (spectre en traits).

Pour l'**oscilloscope**, `Spectrum` garde les 512 derniers échantillons après un passage à zéro montant, cherché dans la fenêtre précédente : la courbe reste immobile au lieu de défiler. À l'arrêt, la courbe et les crêtes s'éteignent progressivement. Les trois modes d'affichage sont décrits dans [Interface](interface.md#structure-de-la-fenêtre).

## Borne `size_hint`

`AudioDecoder::size_hint` ne renvoie jamais 0 comme borne basse tant que le flux continue. Le convertisseur de canaux de rodio 0.20 calcule `borne − position` et déborde sinon : panique en version debug, valeur absurde en release.

## Volume

Courbe quadratique (`sink.set_volume(v²)`) pour une perception plus linéaire du bouton.

## Diagnostic

`dotplayer.exe --probe <id YouTube | fichier>` ouvre la source, décode 5 s, teste un seek avant et arrière, et pour un fichier local compare la sortie rééchantillonnée à 48 kHz avec une référence. La sortie n'est visible qu'avec la version debug, qui a une console. Avec `DOTPLAYER_DEBUG=1`, les temps de yt-dlp s'affichent aussi.

Related: [Architecture](architecture.md), [YouTube](youtube.md), [Journal des problèmes résolus](journal-des-problemes.md)
