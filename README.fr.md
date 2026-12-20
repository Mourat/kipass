# KiPass

[English](README.md) · [Русский](README.ru.md) · Français

![Fenêtre principale de KiPass](docs/screenshots/main.png)

KiPass est un gestionnaire de mots de passe qui fonctionne avec les bases KeePass. Son code source est ouvert.
Il ouvre et enregistre les mêmes fichiers `.kdbx` que KeePass 2 (KDBX 3.1 et 4.x). Vous pouvez donc garder
une seule base et l'utiliser aussi bien dans KeePass que dans KiPass.

Tous les programmes KiPass partagent un même cœur écrit en Rust. Une base se comporte de la même façon sur chaque système.
L'interface existe en anglais, en russe et en français, selon la langue du système.

## Programmes

| Programme | Systèmes | Page |
|---|---|---|
| KiPass | Linux, Windows, macOS | [Ordinateur](docs/desktop.fr.md) |
| KiPass | Android, iPhone | [Mobile](docs/mobile.fr.md) |
| `kipass-agent` | Linux, macOS, Windows | [Accès pour les agents IA](docs/agents.fr.md) |

## Télécharger

Tous les fichiers sont sur la page des [versions](https://github.com/Mourat/kipass/releases). Chaque programme a sa propre étiquette (tag) :

| Programme | Tag |
|---|---|
| Linux | `vX.Y.Z` |
| Android | `android-vX.Y.Z` |
| Windows | `windows-vX.Y.Z` |
| macOS | `macos-vX.Y.Z` |

- iPhone : pour l'instant, il faut compiler l'application à partir des sources. L'App Store viendra plus tard. Voir [Mobile](docs/mobile.fr.md).
- Android sur Google Play : bientôt.

## Confidentialité

Voir [docs/PRIVACY.md](docs/PRIVACY.md) (en anglais).

## Licence

GNU General Public License, version 2 ou (à votre choix) toute version ultérieure. Voir `LICENSE`.
L'apparence et le format de fichier suivent KeePass 2 de Dominik Reichl, qui utilise la même licence.
KiPass n'est ni affilié au projet KeePass ni approuvé par lui.

## Crédits

Les icônes viennent de Material Symbols de Google (licence Apache 2.0). Les numéros d'icônes dans la base ne changent pas,
donc KeePass affiche toujours ses propres icônes.
