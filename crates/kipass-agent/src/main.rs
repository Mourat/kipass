//! kipass-agent: read-only access for AI agents to the KiPass groups opened to them.
//!
//! KiPass writes those groups to `<database>.agents.kdbx`, locked with the agents' code.
//! This program opens that copy again for every request, so a synced folder can hand over
//! the newest version, and writes every request to a journal. It never writes the copy.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::{env, fs, process};

use kdbx::{CompositeKey, Database, Entry, Group};
use serde_json::{json, Value};

const USAGE: &str = "kipass-agent: read-only access for AI agents to the KiPass groups opened to them

  kipass-agent setup FILE            remember the agents' copy FILE (name.agents.kdbx); asks for the code
  kipass-agent list                  the entries agents may read
  kipass-agent get NAME [FIELD]      a field of an entry, Password by default
  kipass-agent get NAME --attachment FILE   an attached file, as it is
  kipass-agent env NAME              the entry's own fields as shell variables
  kipass-agent ssh NAME [-- COMMAND] connect to the server of an SSH entry; the key is not shown
  kipass-agent log [COUNT]           the last requests, 20 by default
  kipass-agent mcp                   MCP server on standard input and output

  --agent NAME   who asks, for the journal (also the KIPASS_AGENT variable)

NAME is a title, or Group/Title when titles repeat.
An SSH entry has a private key in the field \"SSH Key\" or as an attached file, the server in
\"Host\" (or the URL), and optionally \"Port\"; the login is the user name.";

const STANDARD: [&str; 5] = ["Title", "UserName", "Password", "URL", "Notes"];
/// Fields of an SSH entry that are not shell variables.
const SSH_FIELDS: [&str; 3] = ["SSH Key", "Host", "Port"];

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let mut agent = env::var("KIPASS_AGENT").unwrap_or_default();
    if let Some(i) = args.iter().position(|a| a == "--agent") {
        if i + 1 < args.len() {
            agent = args.remove(i + 1);
        }
        args.remove(i);
    }
    let agent = if agent.is_empty() { "unknown".to_string() } else { agent };
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match a.as_slice() {
        ["setup", file] => setup(Path::new(file)),
        ["list"] => list(&agent),
        ["get", name] => get(&agent, name, "Password"),
        ["get", name, "--attachment", file] => attachment(&agent, name, file),
        ["get", name, field] => get(&agent, name, field),
        ["env", name] => env_vars(&agent, name),
        ["ssh", name, rest @ ..] => ssh(&agent, name, rest.strip_prefix(&["--"]).unwrap_or(rest)),
        ["log"] => show_log(20),
        ["log", n] => n.parse().map_err(|_| "COUNT must be a number".to_string()).and_then(show_log),
        ["mcp"] => mcp(agent),
        ["--version"] => Ok(println!("kipass-agent {}", env!("CARGO_PKG_VERSION"))),
        _ => Err(USAGE.to_string()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        process::exit(1);
    }
}

// ---- files ----

/// `windows` is the folder variable Windows has instead (APPDATA, LOCALAPPDATA); Linux and macOS use the XDG ones.
fn dir(var: &str, fallback: &str, windows: &str) -> PathBuf {
    let home = || PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(fallback);
    let base = if cfg!(windows) { env::var_os(windows).map(PathBuf::from) } else { env::var_os(var).map(PathBuf::from) };
    base.unwrap_or_else(home).join("kipass-agent")
}

fn config_path() -> PathBuf {
    dir("XDG_CONFIG_HOME", ".config", "APPDATA").join("config")
}

fn log_path() -> PathBuf {
    dir("XDG_STATE_HOME", ".local/state", "LOCALAPPDATA").join("access.log")
}

#[cfg(unix)]
fn private(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn private(_: &Path, _: u32) -> io::Result<()> {
    Ok(())
}

/// Writes a file only its owner can read.
fn write_private(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
        private(d, 0o700)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, b"")?;
    private(&tmp, 0o600)?;
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)
}

struct Config {
    file: PathBuf,
    code: String,
}

fn config() -> Result<Config, String> {
    let text = fs::read_to_string(config_path()).map_err(|_| "Not set up yet: run kipass-agent setup FILE".to_string())?;
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|v| v.trim_end().to_string());
    match (get("file"), get("code")) {
        (Some(file), Some(code)) => Ok(Config { file: file.into(), code }),
        _ => Err(format!("{} is damaged: run kipass-agent setup FILE again", config_path().display())),
    }
}

/// Opens the newest agents' copy. Read anew each time, so a synced folder can fetch a newer one.
fn open() -> Result<Database, String> {
    let c = config()?;
    let data = fs::read(&c.file).map_err(|e| format!("Cannot read {}: {e}", c.file.display()))?;
    let key = CompositeKey::new(Some(&c.code), None).map_err(|e| e.to_string())?;
    Database::open(&data, &key).map_err(|e| match e {
        kdbx::Error::WrongKey => "The agents' code does not open the file: it was changed in KiPass. Run kipass-agent setup again.".to_string(),
        e => format!("Cannot open {}: {e}", c.file.display()),
    })
}

fn setup(file: &Path) -> Result<(), String> {
    let file = fs::canonicalize(file).map_err(|e| format!("{}: {e}", file.display()))?;
    eprint!("Agents' code (KiPass shows it in the settings): ");
    io::stderr().flush().ok();
    // shortcut: on Windows the code shows while typed; hiding it needs the console API. Pipe it in to keep it off the screen.
    let tty = cfg!(unix) && io::stdin().is_terminal() && process::Command::new("stty").arg("-echo").status().is_ok_and(|s| s.success());
    let mut code = String::new();
    let read = io::stdin().lock().read_line(&mut code);
    if tty {
        process::Command::new("stty").arg("echo").status().ok();
        eprintln!();
    }
    read.map_err(|e| e.to_string())?;
    let code = code.trim();
    let data = fs::read(&file).map_err(|e| e.to_string())?;
    Database::open(&data, &CompositeKey::new(Some(code), None).map_err(|e| e.to_string())?).map_err(|e| match e {
        kdbx::Error::WrongKey => "This code does not open the file.".to_string(),
        e => e.to_string(),
    })?;
    write_private(&config_path(), format!("file={}\ncode={code}\n", file.display()).as_bytes()).map_err(|e| e.to_string())?;
    eprintln!("Saved to {}", config_path().display());
    Ok(())
}

// ---- journal ----

/// Time as 2026-12-19T22:40:01Z, without a date library.
fn utc_now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (days, rem) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// One line per request. Never the secret itself.
fn journal(agent: &str, action: &str, what: &str, outcome: &Result<String, String>) {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let line = format!("{}\t{}\t{}\t{}\t{}\n", utc_now(), clean(agent), action, clean(what), if outcome.is_ok() { "ok" } else { "refused" });
    let path = log_path();
    let new = !path.exists();
    let file = fs::create_dir_all(path.parent().expect("has a parent")).and_then(|_| fs::OpenOptions::new().create(true).append(true).open(&path));
    match file {
        Ok(mut f) => {
            if new {
                private(&path, 0o600).ok();
            }
            if f.write_all(line.as_bytes()).is_err() {
                eprintln!("kipass-agent: cannot write the journal {}", path.display());
            }
        }
        Err(e) => eprintln!("kipass-agent: cannot write the journal {}: {e}", path.display()),
    }
}

fn show_log(count: usize) -> Result<(), String> {
    let text = fs::read_to_string(log_path()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    for l in &lines[lines.len().saturating_sub(count)..] {
        println!("{l}");
    }
    Ok(())
}

// ---- entries ----

struct Item {
    path: String,
    entry: Entry,
}

fn walk(g: &Group, prefix: &str, out: &mut Vec<Item>) {
    for e in &g.entries {
        out.push(Item { path: format!("{prefix}{}", e.field("Title")), entry: e.clone() });
    }
    for c in &g.groups {
        walk(c, &format!("{prefix}{}/", c.name), out);
    }
}

fn items(db: &Database) -> Vec<Item> {
    let mut out = Vec::new();
    if let Some(root) = db.root_group() {
        for g in &root.groups {
            walk(g, &format!("{}/", g.name), &mut out);
        }
    }
    out
}

/// By Group/Title, else by a title that only one entry has.
fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    if let Some(i) = items.iter().find(|i| i.path == name) {
        return Ok(i);
    }
    let same: Vec<&Item> = items.iter().filter(|i| i.entry.field("Title").eq_ignore_ascii_case(name) || i.path.eq_ignore_ascii_case(name)).collect();
    match same.as_slice() {
        [one] => Ok(one),
        [] => Err(format!("No entry \"{name}\". Run kipass-agent list.")),
        many => Err(format!("\"{name}\" is not unique, name one of: {}", many.iter().map(|i| i.path.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

fn is_private_key(data: &[u8]) -> bool {
    let s = String::from_utf8_lossy(data);
    s.contains("-----BEGIN") && s.contains("PRIVATE KEY-----")
}

/// Fields that become shell variables: the entry's own fields, not the standard or SSH ones.
fn env_of(e: &Entry) -> Vec<(String, String)> {
    e.fields
        .iter()
        .filter(|f| !STANDARD.contains(&f.key.as_str()) && !SSH_FIELDS.contains(&f.key.as_str()))
        .filter_map(|f| {
            let name: String = f.key.trim().chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
            (!name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit())).then(|| (name, f.value.clone()))
        })
        .collect()
}

struct Ssh {
    host: String,
    port: String,
    user: String,
    key: Vec<u8>,
}

/// The connection of an SSH entry: a private key, and a server from Host or the URL.
fn ssh_of(db: &Database, e: &Entry) -> Option<Ssh> {
    let key = match e.field("SSH Key") {
        "" => e.attachments.iter().filter_map(|n| db.attachment(&e.uuid, n)).find(|d| is_private_key(d))?,
        k => k.as_bytes().to_vec(),
    };
    // ssh://user@host:port, user@host or host
    let url = e.field("URL");
    let url = url.split_once("://").map_or(url, |(_, rest)| rest).trim_end_matches('/');
    let (url_user, hostport) = url.rsplit_once('@').map_or(("", url), |(u, h)| (u, h));
    let (url_host, url_port) = hostport.rsplit_once(':').filter(|(_, p)| p.parse::<u16>().is_ok()).map_or((hostport, ""), |(h, p)| (h, p));
    let pick = |a: &str, b: &str| if a.trim().is_empty() { b.trim().to_string() } else { a.trim().to_string() };
    let host = pick(e.field("Host"), url_host);
    if host.is_empty() {
        return None;
    }
    let mut key = key;
    if !key.ends_with(b"\n") {
        key.push(b'\n'); // ssh refuses a key without the final line break
    }
    Some(Ssh { host, port: pick(e.field("Port"), if url_port.is_empty() { "22" } else { url_port }), user: pick(e.field("UserName"), url_user), key })
}

fn target(s: &Ssh) -> String {
    if s.user.is_empty() { s.host.clone() } else { format!("{}@{}", s.user, s.host) }
}

/// Runs one request: opens the copy, finds the entry, writes the journal.
fn request<T>(agent: &str, action: &str, what: &str, f: impl FnOnce(&Database, &Item) -> Result<T, String>) -> Result<T, String> {
    let name = what.split(" > ").next().unwrap_or(what);
    let result = open().and_then(|db| {
        let all = items(&db);
        let item = find(&all, name)?;
        f(&db, item)
    });
    journal(agent, action, what, &result.as_ref().map(|_| String::new()).map_err(Clone::clone));
    result
}

// ---- commands ----

fn list_text() -> Result<String, String> {
    let db = open()?;
    let mut out = String::new();
    for i in items(&db) {
        let e = &i.entry;
        let mut parts: Vec<String> = e.fields.iter().filter(|f| f.key != "Title" && !f.value.is_empty()).map(|f| f.key.clone()).collect();
        parts.extend(e.attachments.iter().map(|a| format!("file {a}")));
        let ssh = if ssh_of(&db, e).is_some() { " [ssh]" } else { "" };
        out += &format!("{}{ssh}: {}\n", i.path, parts.join(", "));
    }
    Ok(out)
}

fn list(agent: &str) -> Result<(), String> {
    let r = list_text();
    journal(agent, "list", "", &r);
    print!("{}", r?);
    Ok(())
}

fn field_value(item: &Item, field: &str) -> Result<String, String> {
    item.entry.fields.iter().find(|f| f.key.eq_ignore_ascii_case(field)).map(|f| f.value.clone()).ok_or_else(|| format!("{} has no field \"{field}\"", item.path))
}

fn get(agent: &str, name: &str, field: &str) -> Result<(), String> {
    let v = request(agent, "get", &format!("{name} > {field}"), |_, i| field_value(i, field))?;
    println!("{v}");
    Ok(())
}

fn attachment_data(db: &Database, item: &Item, file: &str) -> Result<Vec<u8>, String> {
    db.attachment(&item.entry.uuid, file).ok_or_else(|| format!("{} has no attached file \"{file}\"", item.path))
}

fn attachment(agent: &str, name: &str, file: &str) -> Result<(), String> {
    let data = request(agent, "attachment", &format!("{name} > {file}"), |db, i| attachment_data(db, i, file))?;
    io::stdout().write_all(&data).map_err(|e| e.to_string())
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn env_text(item: &Item) -> String {
    env_of(&item.entry).iter().map(|(k, v)| format!("export {k}={}\n", shell_quote(v))).collect()
}

fn env_vars(agent: &str, name: &str) -> Result<(), String> {
    print!("{}", request(agent, "env", name, |_, i| Ok(env_text(i)))?);
    Ok(())
}

fn ssh(agent: &str, name: &str, command: &[&str]) -> Result<(), String> {
    let s = request(agent, "ssh", name, |db, i| ssh_of(db, &i.entry).ok_or_else(|| format!("{} is not an SSH entry: it needs a private key and a server", i.path)))?;
    let runtime = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(env::temp_dir);
    // a folder of our own: write_private makes its folder owner-only, which a shared temp folder must not be
    let folder = runtime.join(format!("kipass-agent-{}", process::id()));
    let key = folder.join("key");
    write_private(&key, &s.key).map_err(|e| e.to_string())?;
    // shortcut: a key with a passphrase makes ssh ask for it on the terminal; passing the Password field is not done yet.
    let status = process::Command::new("ssh")
        .args(["-i", &key.to_string_lossy(), "-o", "IdentitiesOnly=yes", "-p", &s.port, &target(&s)])
        .args(command)
        .status();
    fs::remove_dir_all(&folder).ok();
    let code = status.map_err(|e| format!("Cannot start ssh: {e}. Install the OpenSSH client (on Windows: Settings, Optional features)."))?.code().unwrap_or(1);
    process::exit(code)
}

// ---- MCP ----

fn tools() -> Value {
    let name = json!({"type": "string", "description": "Title of the entry, or Group/Title when titles repeat"});
    json!([
        {"name": "list_secrets", "description": "Entries this agent may read, with the names of their fields and attached files (no values). [ssh] marks entries with a server to connect to.",
         "inputSchema": {"type": "object", "properties": {}}},
        {"name": "get_secret", "description": "The value of one field of an entry: Password by default, or UserName, URL, Notes, or a field of the entry's own.",
         "inputSchema": {"type": "object", "properties": {"name": name, "field": {"type": "string", "description": "Field name, Password by default"}}, "required": ["name"]}},
        {"name": "get_env", "description": "The entry's own fields as shell variables (export NAME='value' lines), like a .env file.",
         "inputSchema": {"type": "object", "properties": {"name": name}, "required": ["name"]}},
        {"name": "get_attachment", "description": "An attached file of an entry: its text, or base64 for binary data.",
         "inputSchema": {"type": "object", "properties": {"name": name, "file": {"type": "string"}}, "required": ["name", "file"]}},
        {"name": "ssh_info", "description": "Server, port and login of an SSH entry, and the shell command that connects with its key without showing the key.",
         "inputSchema": {"type": "object", "properties": {"name": name}, "required": ["name"]}},
    ])
}

fn call(agent: &str, tool: &str, a: &Value) -> Result<String, String> {
    let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let name = s("name");
    match tool {
        "list_secrets" => {
            let r = list_text();
            journal(agent, "list", "", &r);
            r
        }
        "get_secret" => {
            let field = Some(s("field")).filter(|f| !f.is_empty()).unwrap_or_else(|| "Password".into());
            request(agent, "get", &format!("{name} > {field}"), |_, i| field_value(i, &field))
        }
        "get_env" => request(agent, "env", &name, |_, i| Ok(env_text(i))),
        "get_attachment" => {
            let file = s("file");
            request(agent, "attachment", &format!("{name} > {file}"), |db, i| {
                let data = attachment_data(db, i, &file)?;
                Ok(String::from_utf8(data.clone()).unwrap_or_else(|_| format!("base64:{}", kdbx::b64_encode(&data))))
            })
        }
        "ssh_info" => request(agent, "ssh_info", &name, |db, i| {
            let ssh = ssh_of(db, &i.entry).ok_or_else(|| format!("{} is not an SSH entry", i.path))?;
            Ok(format!(
                "server: {}\nport: {}\nlogin: {}\nconnect: kipass-agent ssh {} -- <command>",
                ssh.host,
                ssh.port,
                ssh.user,
                shell_quote(&i.path)
            ))
        }),
        _ => Err(format!("Unknown tool {tool}")),
    }
}

/// MCP over standard input and output: one JSON-RPC message per line.
fn mcp(mut agent: String) -> Result<(), String> {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            let reply = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "parse error"}});
            writeln!(out, "{reply}").map_err(|e| e.to_string())?;
            continue;
        };
        let Some(id) = msg.get("id").cloned() else { continue }; // a notification needs no answer
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let result = match msg.get("method").and_then(Value::as_str).unwrap_or("") {
            "initialize" => {
                if agent == "unknown" {
                    if let Some(n) = params.pointer("/clientInfo/name").and_then(Value::as_str) {
                        agent = n.to_string();
                    }
                }
                let version = params.get("protocolVersion").cloned().unwrap_or(json!("2025-06-18"));
                Ok(json!({"protocolVersion": version, "capabilities": {"tools": {}}, "serverInfo": {"name": "kipass-agent", "version": env!("CARGO_PKG_VERSION")}}))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => {
                let tool = params.get("name").and_then(Value::as_str).unwrap_or("");
                let r = call(&agent, tool, params.get("arguments").unwrap_or(&Value::Null));
                let (text, error) = match r {
                    Ok(t) => (t, false),
                    Err(e) => (e, true),
                };
                Ok(json!({"content": [{"type": "text", "text": text}], "isError": error}))
            }
            m => Err(json!({"code": -32601, "message": format!("unknown method {m}")})),
        };
        let reply = match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
        };
        writeln!(out, "{reply}").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_without_a_library() {
        assert_eq!(utc_now().len(), 20);
    }

    #[test]
    fn env_names_and_quotes() {
        let mut e = Entry::default();
        e.fields = vec![
            kdbx::Field { key: "Password".into(), value: "x".into(), protected: true },
            kdbx::Field { key: "api token".into(), value: "it's".into(), protected: true },
            kdbx::Field { key: "Host".into(), value: "h".into(), protected: false },
        ];
        assert_eq!(env_of(&e), [("API_TOKEN".to_string(), "it's".to_string())]);
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }
}
