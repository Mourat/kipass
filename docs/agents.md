# Access for AI agents: kipass-agent

English · [Русский](agents.ru.md) · [Français](agents.fr.md) · [Main page](../README.md)

## What it is for

AI agents and scripts sometimes need a password, a token or an SSH key. Do not give them your main database.
Give them a separate small database, the agents' database. Put in it only the entries an agent may use.

- The agent reads secrets only. It cannot change anything.
- The agent never gets your master password or your personal database.
- Every request goes into a journal.

`kipass-agent` is the small command line program that reads this database for the agent. It also works as an MCP server.

## Create the agents' database

In KiPass choose File, "Create agents' database..." (on Android and iPhone, the same action is in the app). KiPass:

1. makes a small database with a long generated password, the agents' code;
2. shows the code once;
3. opens the database.

Fill it like any other database: copy in only the entries an agent may use.
The code is the only password of this database, so keep it as safe as any password. To change it, make a new database.

## Set up

Build the program for the system of the agent (see the end of this page). Then run:

```bash
kipass-agent setup /path/to/agents.kdbx            # asks for the agents' code and the mode
kipass-agent setup /path/to/agents.kdbx --mode memory
```

`setup` checks that the code opens the file and saves the file path, the code and the mode in a settings file that only your user can read.
If the code in KiPass changes later, run `setup` again.

## Commands

| Command | What it does |
|---|---|
| `kipass-agent list` | Lists the entries an agent may read: names, fields and attached files, no values. |
| `kipass-agent get NAME [FIELD]` | Prints a field of an entry. Password by default. |
| `kipass-agent get NAME --attachment FILE` | Prints an attached file as it is. |
| `kipass-agent env NAME` | Prints the entry's own fields as shell variables (`export NAME='value'`). |
| `kipass-agent ssh NAME [-- COMMAND]` | Connects to the server of an SSH entry with its key. The key is not shown. |
| `kipass-agent log [COUNT]` | Shows the last requests, 20 by default. |
| `kipass-agent mcp` | Runs an MCP server on standard input and output. |
| `kipass-agent serve` | Memory mode: keeps the database open and answers the other commands. |
| `kipass-agent stop` | Stops that server. |
| `kipass-agent setup FILE [--mode file\|memory]` | Remembers the agents' database. |

`NAME` is the title of an entry, or `Group/Title` when titles repeat.

Examples:

```bash
kipass-agent get "GitHub token"           # the password
kipass-agent get "Mail" UserName          # another field
kipass-agent env "Cloud API"                 # fields of the entry as shell variables
kipass-agent ssh "Servers/prod" -- uptime # run a command on the server
```

`env` skips the standard fields (Title, UserName, Password, URL, Notes) and the SSH fields. A field name becomes a variable name:
upper case, other characters turned into `_`.

To tell the journal who asks, add `--agent NAME` to a command, or set the `KIPASS_AGENT` variable. Without it the journal says "unknown".

### SSH entries

An SSH entry is an ordinary entry with these data:

- the private key in a field named `SSH Key`, or as an attached file;
- the server in the field `Host`, or in the URL (`ssh://user@host:port`, `user@host` or `host`);
- optionally `Port` (22 by default);
- the login in the user name.

`kipass-agent ssh` needs the OpenSSH client (`ssh`). On Windows, turn it on in Settings, Optional features.
A key with a passphrase is not supported yet: `ssh` will ask for the passphrase in the terminal.

## Two speed modes

| Mode | How it works | Time per `get` (measured) |
|---|---|---|
| `file` (default) | The file is opened for every request. Nothing stays in memory. | about 2.6 ms |
| `memory` | `kipass-agent serve` keeps the database open in a background process. | about 1.2 ms |

In `memory` mode the commands talk to the server through a socket that only your user can use. The server checks the file before each answer
and opens it again if it changed. If the server is not running, the commands read the file. Stop the server with `kipass-agent stop`.
Memory mode works on Linux and macOS only. On Windows `setup` switches to file mode.

```bash
kipass-agent setup /path/to/agents.kdbx --mode memory
kipass-agent serve &
```

## Journal and settings

Every request is written to the journal. Read it with `kipass-agent log`.

| | Linux and macOS | Windows |
|---|---|---|
| Settings | `~/.config/kipass-agent/config` (or `$XDG_CONFIG_HOME/kipass-agent/config`) | `%APPDATA%\kipass-agent\config` |
| Journal | `~/.local/state/kipass-agent/access.log` (or `$XDG_STATE_HOME/kipass-agent/access.log`) | `%LOCALAPPDATA%\kipass-agent\access.log` |

The settings file holds the agents' code in plain text. Only your user can read it. Do not copy it to other places.

## Synced folders

The agents' database can lie in a synced folder: Teledisk, S3 or any sync tool. The file is read again for every request, so the newest version is always used.
In memory mode the server opens the file again when it changes.

## Use as an MCP server

Many agent programs can start an MCP server. Give such a program this command:

```
kipass-agent mcp --agent my-agent
```

The server offers these tools: `list_secrets`, `get_secret`, `get_env`, `get_attachment` and `ssh_info`.
They read the same data as the commands above. `ssh_info` gives the server, the port, the login and the shell command that connects with the key without showing it.
Run `kipass-agent setup` on the same machine and user first.

## Build

```bash
cargo build --release -p kipass-agent
```

To build for Windows or macOS from Linux, install `cargo-zigbuild`, then:

```bash
cargo install cargo-zigbuild
cargo zigbuild --release -p kipass-agent --target x86_64-pc-windows-gnu
cargo zigbuild --release -p kipass-agent --target aarch64-apple-darwin
```
