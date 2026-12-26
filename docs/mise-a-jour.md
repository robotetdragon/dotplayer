---
title: Mise à jour en un clic
date: 2026-12-20
tags: [oto-player, mise-a-jour, securite]
icon: LiRefreshCw
sources: [src/maj.rs]
---

# Mise à jour en un clic

Disponible à partir de la 0.3.0. Les versions plus anciennes ne cherchent rien : il faut y installer la 0.3.0 à la main.

## Ce que voit l'utilisateur

Au démarrage, Oto Player demande une fois à GitHub quelle est la dernière version. S'il y en a une plus récente, un bouton **METTRE À JOUR : 0.3.1** remplace le numéro de version en haut de la fenêtre. Un clic télécharge l'installateur, ferme Oto Player, demande l'autorisation de Windows, installe et rouvre. Le résultat s'affiche sur l'écran.

L'onglet SYSTÈME permet de ne plus chercher les nouvelles versions.

## Comment

1. `maj::cherche` lit la dernière version publiée avec le `curl.exe` de Windows : pas de client réseau à ajouter.
2. `maj::telecharge` enregistre `DotPlayer-<version>.msi` dans `%TEMP%\dotplayer-maj`.
3. `signature_valable` demande à Windows (`WinVerifyTrust`) si le fichier est intact, puis compare son signataire au certificat inclus dans l'appli, `packaging/dotplayer-public.der`.
4. Une copie d'Oto Player attend la fermeture de l'original, verrouille le MSI, le vérifie une seconde fois et lance `msiexec /passive`.
5. Elle rouvre Oto Player avec `--a-jour` ou `--maj-ratee`.

Windows Installer refuse lui-même de revenir à une version plus ancienne : un vieux MSI, bien signé mais renommé, ne s'installe pas.

Seul un Oto Player installé dans Program Files cherche les mises à jour.

> [!IMPORTANT]
> Changer de certificat couperait la mise à jour des versions déjà installées. Il faudrait publier d'abord une version qui accepte l'ancien et le nouveau.

## Essayer sans publier

Dans une version de développement seulement :

| Variable | Rôle |
|---|---|
| `DOTPLAYER_VERSIONS` | adresse d'un faux serveur de versions, sur `127.0.0.1` |
| `DOTPLAYER_MSIEXEC` | programme lancé à la place de `msiexec.exe` |
| `DOTPLAYER_LANGUE` | langue de Windows simulée, par exemple `de` |
| `DOTPLAYER_ESSAI` | gestes rejoués dans la fenêtre (`src/essai.rs`) |

Le test de signature demande un vrai MSI : `DOTPLAYER_MSI=<chemin> cargo test -- --ignored`.

## Essayé

Avec un faux serveur de versions et un faux `msiexec`, le 20 décembre 2026 : réussite, installation annulée, fichier abîmé et fichier signé par un autre.

En vrai, le même jour : de la 0.3.0 à la 0.3.1 par le bouton, depuis GitHub. Le journal de Windows montre une installation réussie, lancée depuis `%TEMP%\dotplayer-maj`.

Pour vérifier d'où vient une installation : Observateur d'événements, journal Application, source `MsiInstaller`, événement 1040. Il donne le chemin du MSI.

Related: [Compilation et installation](compilation-et-installation.md), [Intégration Windows](integration-windows.md)
