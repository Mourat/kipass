# KiPass pour Linux, Windows et macOS

[English](desktop.md) · [Русский](desktop.ru.md) · Français · [Page principale](../README.fr.md)

![Fenêtre principale de KiPass](screenshots/main.png)

KiPass ouvre et enregistre les bases KeePass (`.kdbx`, KDBX 3.1 et 4.x). Vous pouvez utiliser une même base dans KeePass et dans KiPass.
Sous Linux, le programme reprend les fenêtres, les menus et les raccourcis de KeePass 2, avec des icônes rondes. Sous Windows et macOS, il ressemble à une application native du système.

## Fonctions

- Ouvre une base avec un mot de passe maître, un fichier clé, ou les deux. Crée de nouvelles bases. Change la clé maître.
- Plusieurs bases ouvertes en même temps. Un sélecteur permet de passer de l'une à l'autre.
- Déverrouillage rapide (Windows et macOS) : Windows Hello, Touch ID ou code PIN à 4 chiffres. Un seul PIN pour toutes vos bases.
  Après trois PIN erronés, l'application oublie le déverrouillage rapide et demande le mot de passe maître.
- Entrées et groupes : recherche, générateur de mots de passe, copie avec effacement automatique du presse-papiers, icônes, champs personnalisés.
- Codes à usage unique (TOTP).
- Pièces jointes.
- Historique d'une entrée. Une ancienne version peut être restaurée.
- Corbeille. Les entrées supprimées peuvent être récupérées.
- Copies de sauvegarde dans un dossier de votre choix.
- Verrouillage par un bouton, après un temps d'inactivité, et quand vous quittez l'application. Windows et macOS verrouillent aussi dans d'autres cas (réduction de la fenêtre, veille, verrouillage de l'écran).
- Base pour les agents : Fichier, « Créer une base pour les agents ». Voir [Accès pour les agents IA](agents.fr.md).
- Saisie automatique : sous Linux seulement. Ctrl+V sur une entrée choisie, ou Ctrl+Alt+A dans n'importe quelle fenêtre.
- Mises à jour : l'application consulte les versions de ce dépôt sur GitHub.

À l'enregistrement, KiPass écrit un fichier temporaire, garde l'ancienne version sous `<nom>.kdbx.bak`, puis remplace la base.
Essayez d'abord le programme sur une copie de votre base.

## Installation

### Linux

Il faut un Linux 64 bits avec GTK 4.10 ou plus récent, par exemple Ubuntu 24.04 ou plus récent. La saisie automatique demande GNOME sous Wayland.

1. Sur la page des [versions](https://github.com/Mourat/kipass/releases) (tag de la forme `vX.Y.Z`), téléchargez `kipass-linux-x86_64`
   et `install-kipass.sh` dans le même dossier.
2. Ouvrez un terminal dans ce dossier et lancez `sh install-kipass.sh`.
3. Fermez la session, puis rouvrez-la une fois. GNOME active alors l'extension de saisie automatique.

KiPass apparaît dans le menu des applications. Pour le retirer : `sh install-kipass.sh --remove`. Vos bases et vos réglages restent.

### Windows

Windows 10 ou 11, 64 bits.

1. Sur la page des [versions](https://github.com/Mourat/kipass/releases) (tag `windows-vX.Y.Z`), téléchargez `KiPass-X.Y.Z.msi`.
2. Lancez le fichier. Il s'installe pour votre utilisateur seulement et ne demande pas les droits d'administrateur.
3. L'installeur n'est pas signé, donc SmartScreen peut afficher un avertissement. Cliquez sur « Informations complémentaires », puis sur « Exécuter quand même ».

### macOS

macOS 13 ou plus récent, processeur Apple Silicon.

1. Sur la page des [versions](https://github.com/Mourat/kipass/releases) (tag `macos-vX.Y.Z`), téléchargez `KiPass-X.Y.Z.dmg`.
2. Ouvrez-le et faites glisser KiPass dans Applications.
3. L'application est signée avec un certificat auto-signé, donc macOS bloque le premier lancement. Ouvrez Réglages Système, Confidentialité et sécurité, puis cliquez sur « Ouvrir quand même » à côté de KiPass.

## Captures d'écran (Linux)

| Éditeur d'entrée | Générateur de mots de passe |
|---|---|
| ![Éditeur d'entrée](screenshots/entry.png) | ![Générateur de mots de passe](screenshots/generator.png) |
| **Saisie automatique : choix de l'entrée** | **Clé maître** |
| ![Liste des entrées pour la saisie automatique](screenshots/autotype.png) | ![Saisie de la clé maître](screenshots/master-key.png) |

Les captures montrent une base de démonstration avec des données inventées.

## Saisie automatique (Linux)

Choisissez une entrée et appuyez sur Ctrl+V. KiPass se réduit et tape dans la fenêtre qui était active avant.
Sous GNOME (Wayland), le bureau demande une fois l'autorisation de contrôler le clavier. Seuls les caractères de la disposition de clavier active peuvent être tapés.

Saisie automatique globale : appuyez sur Ctrl+Alt+A dans n'importe quelle fenêtre. KiPass cherche l'entrée dont le titre fait partie du titre de la fenêtre
(ou dont une association de fenêtre KeePass correspond). S'il n'y en a qu'une, il tape tout de suite. Sinon, il affiche une liste.
Si la base est verrouillée, KiPass demande d'abord la clé maître, puis tape. Si KiPass n'est pas lancé, le raccourci le démarre.
L'installeur configure le raccourci et une petite extension GNOME Shell qui indique à KiPass le titre de la fenêtre active.
Sans l'extension, KiPass affiche toujours la liste.

## Compiler à partir des sources

- Linux : il faut Rust ([rustup.rs](https://rustup.rs)) et GTK 4.10 ou plus récent.

  ```bash
  sudo apt install build-essential pkg-config libgtk-4-dev   # une fois
  cargo build --release
  ./target/release/kipass [base.kdbx]
  ```

- Windows : voir [windows/README.md](../windows/README.md) (en anglais).
- macOS : voir [macos/README.md](../macos/README.md) (en anglais).

Organisation du code : `crates/kipass` est l'application Linux, `windows/` et `macos/` contiennent les interfaces des deux autres systèmes.
`crates/kdbx` lit et écrit les fichiers KDBX, et `crates/kipass-core` est l'API de session commune à toutes les applications sauf Linux.
Avec la fonction `ffi`, `kipass-core` offre son API par UniFFI. Pour créer les liaisons Swift, lancez
`cargo build -p kipass-core --features bindgen`, puis
`cargo run -p kipass-core --features bindgen --bin uniffi-bindgen -- generate --library target/debug/libkipass_core.so --language swift --out-dir <dossier>`.
Pour C# : `uniffi-bindgen-cs --library target/debug/libkipass_core.so --out-dir <dossier>`.
