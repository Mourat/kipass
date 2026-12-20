# KiPass pour Android et iPhone

[English](mobile.md) · [Русский](mobile.ru.md) · Français · [Page principale](../README.fr.md)

KiPass ouvre et enregistre les bases KeePass (`.kdbx`, KDBX 3.1 et 4.x) sur votre téléphone. Il lit les mêmes fichiers que KeePass et KiPass sur l'ordinateur.

## Fonctions

- Ouvre une base avec un mot de passe maître, un fichier clé, ou les deux.
- Plusieurs bases ouvertes en même temps, avec un sélecteur.
- Déverrouillage rapide avec un seul PIN à 4 chiffres pour toutes les bases. Android propose aussi l'empreinte digitale, l'iPhone Face ID ou Touch ID.
  Après trois PIN erronés, l'application demande le mot de passe maître.
- Entrées et groupes : recherche, générateur de mots de passe, copie (le mot de passe copié quitte le presse-papiers après 30 secondes), icônes, champs personnalisés.
- Codes à usage unique (TOTP). Ajoutez un code en scannant un QR code, ou importez tous les comptes de Google Authenticator avec son QR code d'export.
- Pièces jointes, historique d'une entrée, corbeille.
- Copies de sauvegarde dans un dossier de votre choix.
- Base pour les agents : créez-la dans l'application. Voir [Accès pour les agents IA](agents.fr.md).
- Remplissage automatique dans les applications et les navigateurs : sur Android seulement. KiPass ne donne un mot de passe qu'après votre appui.
  L'application iPhone n'a pas encore de remplissage automatique.
- Mises à jour : la version Android de GitHub consulte les versions de ce dépôt, télécharge la nouvelle et l'installe.
  La version Google Play n'a pas de mise à jour intégrée et n'utilise pas Internet. Sur iPhone, il n'y a pas de mise à jour intégrée : elles viendront de l'App Store.

## Où se trouve la base

Le fichier peut être dans n'importe quel dossier que le sélecteur de fichiers du système sait ouvrir : stockage du téléphone, iCloud Drive, Google Drive, Teledisk ou une autre application de cloud.
KiPass écrit les changements directement dans le fichier, donc l'application de cloud le synchronise comme d'habitude.
Sur iPhone, l'application reçoit l'accès au seul fichier choisi, pas à son dossier. Elle écrit donc sur place et ne crée pas de `.bak` à côté.
Choisissez un dossier de sauvegarde dans les réglages : c'est votre filet de sécurité.

## Installation

### Android

Android 8.0 ou plus récent.

1. Sur la page des [versions](https://github.com/Mourat/kipass/releases) (tag `android-vX.Y.Z`), téléchargez `KiPass-X.Y.Z.apk`.
2. Ouvrez le fichier. Android demande d'autoriser l'installation depuis cette source : autorisez-la.
3. Chrome demande une étape de plus pour le remplissage automatique. Dans KiPass, ouvrez Réglages, Remplissage automatique, « Activer dans Chrome », puis choisissez « Remplir avec un autre service ».

Google Play : bientôt.

### iPhone

iOS 17 ou plus récent. Pour l'instant, il faut compiler l'application à partir des sources sur un Mac avec Xcode, puis l'installer sur le téléphone. L'App Store viendra plus tard.
Les étapes sont dans [ios/README.md](../ios/README.md) (en anglais).

## Compiler à partir des sources

- Android : voir [android/README.md](../android/README.md). La version pour GitHub se compile avec `cd android && ./gradlew :app:assembleGithubRelease`. Il faut JDK 21.
- iPhone : voir [ios/README.md](../ios/README.md).
