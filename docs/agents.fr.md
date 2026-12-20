# Accès pour les agents IA : kipass-agent

[English](agents.md) · [Русский](agents.ru.md) · Français · [Page principale](../README.fr.md)

## À quoi cela sert

Les agents IA et les scripts ont parfois besoin d'un mot de passe, d'un jeton ou d'une clé SSH. Ne leur donnez pas votre base principale.
Donnez-leur une petite base à part, la base des agents. Mettez-y seulement les entrées qu'un agent a le droit d'utiliser.

- L'agent lit les secrets, rien de plus. Il ne peut rien modifier.
- L'agent n'obtient jamais votre mot de passe maître ni votre base personnelle.
- Chaque requête est inscrite dans un journal.

`kipass-agent` est un petit programme en ligne de commande qui lit cette base pour l'agent. Il fonctionne aussi comme serveur MCP.

## Créer la base des agents

Dans KiPass, choisissez Fichier, « Créer une base pour les agents... » (sur Android et iPhone, la même action est dans l'application). KiPass :

1. crée une petite base avec un long mot de passe généré, le code des agents ;
2. montre le code une seule fois ;
3. ouvre la base.

Remplissez-la comme n'importe quelle base : copiez-y seulement les entrées qu'un agent peut utiliser.
Le code est le seul mot de passe de cette base, gardez-le donc aussi précieusement que n'importe quel mot de passe. Pour le changer, créez une nouvelle base.

## Configuration

Compilez le programme pour le système où travaille l'agent (voir la fin de cette page). Puis lancez :

```bash
kipass-agent setup /chemin/vers/agents.kdbx        # demande le code des agents et le mode
kipass-agent setup /chemin/vers/agents.kdbx --mode memory
```

`setup` vérifie que le code ouvre le fichier, puis enregistre le chemin du fichier, le code et le mode dans un fichier de réglages que seul votre utilisateur peut lire.
Si le code change plus tard dans KiPass, relancez `setup`.

## Commandes

| Commande | Ce qu'elle fait |
|---|---|
| `kipass-agent list` | Liste les entrées qu'un agent peut lire : noms, champs et fichiers joints, sans les valeurs. |
| `kipass-agent get NOM [CHAMP]` | Affiche un champ d'une entrée. Le mot de passe par défaut. |
| `kipass-agent get NOM --attachment FICHIER` | Affiche un fichier joint tel quel. |
| `kipass-agent env NOM` | Affiche les champs propres à l'entrée comme variables du shell (`export NOM='valeur'`). |
| `kipass-agent ssh NOM [-- COMMANDE]` | Se connecte au serveur d'une entrée SSH avec sa clé. La clé n'est pas affichée. |
| `kipass-agent log [NOMBRE]` | Affiche les dernières requêtes, 20 par défaut. |
| `kipass-agent mcp` | Lance un serveur MCP sur l'entrée et la sortie standard. |
| `kipass-agent serve` | Mode memory : garde la base ouverte et répond aux autres commandes. |
| `kipass-agent stop` | Arrête ce serveur. |
| `kipass-agent setup FICHIER [--mode file\|memory]` | Mémorise la base des agents. |

`NOM` est le titre d'une entrée, ou `Groupe/Titre` quand des titres se répètent.

Exemples :

```bash
kipass-agent get "Jeton GitHub"           # le mot de passe
kipass-agent get "Mail" UserName          # un autre champ
kipass-agent env "Cloud API"                 # les champs de l'entrée comme variables du shell
kipass-agent ssh "Servers/prod" -- uptime # lancer une commande sur le serveur
```

`env` ignore les champs standard (Title, UserName, Password, URL, Notes) et les champs SSH. Le nom d'un champ devient un nom de variable :
en majuscules, les autres caractères remplacés par `_`.

Pour que le journal indique qui demande, ajoutez `--agent NOM` à la commande, ou définissez la variable `KIPASS_AGENT`. Sinon le journal indique « unknown ».

### Entrées SSH

Une entrée SSH est une entrée ordinaire avec ces données :

- la clé privée dans un champ nommé `SSH Key`, ou dans un fichier joint ;
- le serveur dans le champ `Host`, ou dans l'URL (`ssh://utilisateur@hôte:port`, `utilisateur@hôte` ou `hôte`) ;
- en option `Port` (22 par défaut) ;
- l'identifiant dans le nom d'utilisateur.

`kipass-agent ssh` demande le client OpenSSH (`ssh`). Sous Windows, activez-le dans Paramètres, Fonctionnalités facultatives.
Les clés protégées par une phrase secrète ne sont pas encore gérées : `ssh` demandera la phrase dans le terminal.

## Deux modes de vitesse

| Mode | Fonctionnement | Durée d'un `get` (mesurée) |
|---|---|---|
| `file` (par défaut) | Le fichier est ouvert à chaque requête. Rien ne reste en mémoire. | environ 2,6 ms |
| `memory` | `kipass-agent serve` garde la base ouverte dans un processus en arrière-plan. | environ 1,2 ms |

En mode `memory`, les commandes parlent au serveur par un socket que seul votre utilisateur peut utiliser. Avant chaque réponse, le serveur vérifie le fichier
et le rouvre s'il a changé. Si le serveur ne tourne pas, les commandes lisent le fichier. Arrêtez le serveur avec `kipass-agent stop`.
Le mode memory fonctionne sous Linux et macOS seulement. Sous Windows, `setup` passe en mode file.

```bash
kipass-agent setup /chemin/vers/agents.kdbx --mode memory
kipass-agent serve &
```

## Journal et réglages

Chaque requête est inscrite dans le journal. Lisez-le avec `kipass-agent log`.

| | Linux et macOS | Windows |
|---|---|---|
| Réglages | `~/.config/kipass-agent/config` (ou `$XDG_CONFIG_HOME/kipass-agent/config`) | `%APPDATA%\kipass-agent\config` |
| Journal | `~/.local/state/kipass-agent/access.log` (ou `$XDG_STATE_HOME/kipass-agent/access.log`) | `%LOCALAPPDATA%\kipass-agent\access.log` |

Le fichier de réglages contient le code des agents en clair. Seul votre utilisateur peut le lire. Ne le copiez pas ailleurs.

## Dossiers synchronisés

La base des agents peut se trouver dans un dossier synchronisé : Teledisk, S3 ou tout autre outil de synchronisation. Le fichier est relu à chaque requête, donc la version la plus récente est toujours utilisée.
En mode memory, le serveur rouvre le fichier quand il change.

## Utilisation comme serveur MCP

Beaucoup de programmes d'agents savent lancer un serveur MCP. Donnez à un tel programme cette commande :

```
kipass-agent mcp --agent mon-agent
```

Le serveur propose les outils `list_secrets`, `get_secret`, `get_env`, `get_attachment` et `ssh_info`.
Ils lisent les mêmes données que les commandes ci-dessus. `ssh_info` donne le serveur, le port, l'identifiant et la commande shell qui se connecte avec la clé sans l'afficher.
Lancez d'abord `kipass-agent setup` sur la même machine, avec le même utilisateur.

## Compilation

```bash
cargo build --release -p kipass-agent
```

Pour compiler pour Windows ou macOS depuis Linux, installez `cargo-zigbuild`, puis :

```bash
cargo install cargo-zigbuild
cargo zigbuild --release -p kipass-agent --target x86_64-pc-windows-gnu
cargo zigbuild --release -p kipass-agent --target aarch64-apple-darwin
```
