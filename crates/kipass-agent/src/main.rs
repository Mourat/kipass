//! kipass-agent: read-only access for AI agents to the agents' database.
//!
//! The agents' database is a separate KDBX file, locked with the agents' code (KiPass makes
//! it: File, Create agents' database). In `file` mode this program opens it for every
//! request. In `memory` mode `kipass-agent serve` keeps it open and answers through a local
//! socket; it reopens the file when it changed, so a synced folder still gives fresh data.
//! Every request goes to a journal. The database is never written.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::{env, fs, process};

use kdbx::{CompositeKey, Database, Entry, Group};
use serde_json::{json, Value};

const USAGE: &str = "kipass-agent: read-only access for AI agents to the agents' database

  kipass-agent setup FILE [--mode file|memory]
                                     remember the agents' database FILE; asks for the code
                                     (and for the mode, unless --mode is given)
  kipass-agent list                  the entries agents may read
  kipass-agent get NAME [FIELD]      a field of an entry, Password by default
  kipass-agent get NAME --attachment FILE   an attached file, as it is
  kipass-agent env NAME              the entry's own fields as shell variables
  kipass-agent ssh NAME [-- COMMAND] connect to the server of an SSH entry; the key is not shown
  kipass-agent log [COUNT]           the last requests, 20 by default
  kipass-agent mcp                   MCP server on standard input and output
  kipass-agent serve                 memory mode: keep the database open and answer the other commands
  kipass-agent stop                  stop that server

Modes: file (default) opens the file for every request, nothing stays in memory.
memory is faster: the server keeps the database open, checks the file for changes
before each answer, and the commands fall back to the file when it is not running.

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
        ["setup", file] => setup(Path::new(file), None),
        ["setup", file, "--mode", mode] | ["setup", "--mode", mode, file] => setup(Path::new(file), Some(mode)),
        ["serve"] => serve(),
        ["stop"] => stop(),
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
    memory: bool,
}

fn config() -> Result<Config, String> {
    let text = fs::read_to_string(config_path()).map_err(|_| "Not set up yet: run kipass-agent setup FILE".to_string())?;
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|v| v.trim_end().to_string());
    match (get("file"), get("code")) {
        (Some(file), Some(code)) => Ok(Config { file: file.into(), code, memory: get("mode").as_deref() == Some("memory") }),
        _ => Err(format!("{} is damaged: run kipass-agent setup FILE again", config_path().display())),
    }
}

/// Opens the newest agents' database.
fn open_with(c: &Config) -> Result<Database, String> {
    let data = fs::read(&c.file).map_err(|e| format!("Cannot read {}: {e}", c.file.display()))?;
    let key = CompositeKey::new(Some(&c.code), None).map_err(|e| e.to_string())?;
    Database::open(&data, &key).map_err(|e| match e {
        kdbx::Error::WrongKey => "The agents' code does not open the file: it was changed in KiPass. Run kipass-agent setup again.".to_string(),
        e => format!("Cannot open {}: {e}", c.file.display()),
    })
}

fn setup(file: &Path, mode: Option<&str>) -> Result<(), String> {
    if let Some(m) = mode.filter(|m| !matches!(*m, "file" | "memory")) {
        return Err(format!("Unknown mode {m}: use file or memory"));
    }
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
    let mode = match mode {
        Some(m) => m.to_string(),
        // A piped code means a script: keep the default instead of waiting for an answer.
        None if io::stdin().is_terminal() => {
            eprint!("Mode: file (opens the file for every request) or memory (a server keeps it open, faster) [file]: ");
            io::stderr().flush().ok();
            let mut m = String::new();
            io::stdin().lock().read_line(&mut m).map_err(|e| e.to_string())?;
            match m.trim() {
                "" | "file" => "file".to_string(),
                "memory" => "memory".to_string(),
                m => return Err(format!("Unknown mode {m}: use file or memory")),
            }
        }
        None => "file".to_string(),
    };
    // shortcut: memory mode needs a Unix socket; other systems use file mode until a named pipe is added.
    let mode = if mode == "memory" && !cfg!(unix) {
        eprintln!("Memory mode needs a Unix system: using file mode.");
        "file".to_string()
    } else {
        mode
    };
    let data = fs::read(&file).map_err(|e| e.to_string())?;
    Database::open(&data, &CompositeKey::new(Some(code), None).map_err(|e| e.to_string())?).map_err(|e| match e {
        kdbx::Error::WrongKey => "This code does not open the file.".to_string(),
        e => e.to_string(),
    })?;
    write_private(&config_path(), format!("file={}\ncode={code}\nmode={mode}\n", file.display()).as_bytes()).map_err(|e| e.to_string())?;
    eprintln!("Saved to {} (mode {mode})", config_path().display());
    // A running server holds the old settings.
    if via_server("", "stop", "", "").is_some() {
        eprintln!("Stopped the running server.");
    }
    if mode == "memory" {
        eprintln!("Start the server: kipass-agent serve &");
    }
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
fn journal(agent: &str, action: &str, what: &str, ok: bool) {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let line = format!("{}\t{}\t{}\t{}\t{}\n", utc_now(), clean(agent), action, clean(what), if ok { "ok" } else { "refused" });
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
        walk(&root, "", &mut out);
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

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn env_text(item: &Item) -> String {
    env_of(&item.entry).iter().map(|(k, v)| format!("export {k}={}\n", shell_quote(v))).collect()
}

fn list_text(db: &Database) -> String {
    let mut out = String::new();
    for i in items(db) {
        let e = &i.entry;
        let mut parts: Vec<String> = e.fields.iter().filter(|f| f.key != "Title" && !f.value.is_empty()).map(|f| f.key.clone()).collect();
        parts.extend(e.attachments.iter().map(|a| format!("file {a}")));
        let ssh = if ssh_of(db, e).is_some() { " [ssh]" } else { "" };
        out += &format!("{}{ssh}: {}\n", i.path, parts.join(", "));
    }
    out
}

fn field_value(item: &Item, field: &str) -> Result<String, String> {
    item.entry.fields.iter().find(|f| f.key.eq_ignore_ascii_case(field)).map(|f| f.value.clone()).ok_or_else(|| format!("{} has no field \"{field}\"", item.path))
}

/// Answers one request from an open database: `op` is list, get, attachment, env, ssh or ssh_info.
fn exec(db: &Database, op: &str, name: &str, arg: &str) -> Result<Vec<u8>, String> {
    if op == "list" {
        return Ok(list_text(db).into_bytes());
    }
    let all = items(db);
    let item = find(&all, name)?;
    let ssh = || ssh_of(db, &item.entry).ok_or_else(|| format!("{} is not an SSH entry: it needs a private key and a server", item.path));
    match op {
        "get" => field_value(item, arg).map(String::into_bytes),
        "attachment" => db.attachment(&item.entry.uuid, arg).ok_or_else(|| format!("{} has no attached file \"{arg}\"", item.path)),
        "env" => Ok(env_text(item).into_bytes()),
        "ssh" => {
            let s = ssh()?;
            Ok(json!({"host": s.host, "port": s.port, "user": s.user, "key": kdbx::b64_encode(&s.key)}).to_string().into_bytes())
        }
        "ssh_info" => {
            let s = ssh()?;
            Ok(format!("server: {}\nport: {}\nlogin: {}\nconnect: kipass-agent ssh {} -- <command>", s.host, s.port, s.user, shell_quote(&item.path)).into_bytes())
        }
        _ => Err(format!("Unknown request {op}")),
    }
}

/// What the journal shows for a request.
fn what_of(op: &str, name: &str, arg: &str) -> String {
    match op {
        "list" => String::new(),
        "get" | "attachment" => format!("{name} > {arg}"),
        _ => name.to_string(),
    }
}

/// Answers from the file, and writes the journal.
fn from_file(c: &Config, agent: &str, op: &str, name: &str, arg: &str) -> Result<Vec<u8>, String> {
    let r = open_with(c).and_then(|db| exec(&db, op, name, arg));
    journal(agent, op, &what_of(op, name, arg), r.is_ok());
    r
}

/// Answers a request: through the server in memory mode when it runs, else from the file.
fn ask(agent: &str, op: &str, name: &str, arg: &str) -> Result<Vec<u8>, String> {
    let c = config()?;
    if c.memory {
        if let Some(r) = via_server(agent, op, name, arg) {
            return r;
        }
    }
    from_file(&c, agent, op, name, arg)
}

fn ask_text(agent: &str, op: &str, name: &str, arg: &str) -> Result<String, String> {
    ask(agent, op, name, arg).map(|b| String::from_utf8_lossy(&b).into_owned())
}

// ---- server (memory mode) ----

/// Where the server listens: a folder only the user can enter, so the socket is theirs alone.
fn socket_path() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("kipass-agent")).unwrap_or_else(|| log_path().parent().expect("has a parent").to_path_buf()).join("server.sock")
}

#[cfg(unix)]
fn via_server(agent: &str, op: &str, name: &str, arg: &str) -> Option<Result<Vec<u8>, String>> {
    use std::os::unix::net::UnixStream;
    let mut s = UnixStream::connect(socket_path()).ok()?;
    let timeout = Some(std::time::Duration::from_secs(30));
    s.set_read_timeout(timeout).ok()?;
    writeln!(s, "{}", json!({"agent": agent, "op": op, "name": name, "arg": arg})).ok()?;
    let mut line = String::new();
    io::BufReader::new(s).read_line(&mut line).ok()?;
    let reply: Value = serde_json::from_str(&line).ok()?;
    let text = |k: &str| reply.get(k).and_then(Value::as_str).unwrap_or("");
    Some(if reply.get("ok") == Some(&Value::Bool(true)) { Ok(kdbx::b64_decode(text("data")).unwrap_or_default()) } else { Err(text("error").to_string()) })
}

#[cfg(not(unix))]
fn via_server(_: &str, _: &str, _: &str, _: &str) -> Option<Result<Vec<u8>, String>> {
    None
}

/// The open database and the file's size and time when it was read.
#[derive(Default)]
struct Cache {
    db: Option<Database>,
    stamp: Option<(std::time::SystemTime, u64)>,
}

/// The database, reopened when the file changed (a stat is cheap), so a synced folder gives fresh data.
fn fresh<'a>(c: &Config, cache: &'a mut Cache) -> Result<&'a Database, String> {
    let stamp = fs::metadata(&c.file).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
    if cache.db.is_none() || stamp.is_none() || stamp != cache.stamp {
        cache.db = None;
        cache.db = Some(open_with(c)?);
        cache.stamp = stamp;
    }
    Ok(cache.db.as_ref().expect("just set"))
}

#[cfg(unix)]
fn serve() -> Result<(), String> {
    use std::os::unix::net::{UnixListener, UnixStream};
    let c = config()?;
    if !c.memory {
        return Err("The mode is file. Run kipass-agent setup FILE --mode memory first.".into());
    }
    let sock = socket_path();
    if via_server("", "ping", "", "").is_some() {
        return Err("The server is already running.".into());
    }
    fs::create_dir_all(sock.parent().expect("has a parent")).and_then(|_| private(sock.parent().expect("has a parent"), 0o700)).map_err(|e| e.to_string())?;
    fs::remove_file(&sock).ok(); // left over from a server that did not stop cleanly
    let listener = UnixListener::bind(&sock).map_err(|e| format!("Cannot listen on {}: {e}", sock.display()))?;
    private(&sock, 0o600).map_err(|e| e.to_string())?;
    let mut cache = Cache::default();
    eprintln!("kipass-agent: serving on {}", sock.display());
    for stream in listener.incoming().flatten() {
        let handle = |stream: UnixStream, cache: &mut Cache| -> Option<bool> {
            // A client that connects and says nothing must not block the others.
            stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok()?;
            let mut line = String::new();
            io::BufReader::new(&stream).read_line(&mut line).ok()?;
            let req: Value = serde_json::from_str(&line).ok()?;
            let f = |k: &str| req.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let (agent, op, name, arg) = (f("agent"), f("op"), f("name"), f("arg"));
            let result = match op.as_str() {
                "stop" | "ping" => Ok(Vec::new()),
                _ => {
                    let r = fresh(&c, cache).and_then(|db| exec(db, &op, &name, &arg));
                    journal(&agent, &op, &what_of(&op, &name, &arg), r.is_ok());
                    r
                }
            };
            let reply = match result {
                Ok(d) => json!({"ok": true, "data": kdbx::b64_encode(&d)}),
                Err(e) => json!({"ok": false, "error": e}),
            };
            writeln!(&stream, "{reply}").ok()?;
            Some(op == "stop")
        };
        if handle(stream, &mut cache) == Some(true) {
            break;
        }
    }
    fs::remove_file(&sock).ok();
    Ok(())
}

#[cfg(not(unix))]
fn serve() -> Result<(), String> {
    Err("Memory mode needs a Unix system; use file mode.".into())
}

fn stop() -> Result<(), String> {
    match via_server("", "stop", "", "") {
        Some(_) => Ok(eprintln!("Stopped.")),
        None => Err("The server is not running.".into()),
    }
}

// ---- commands ----

fn list(agent: &str) -> Result<(), String> {
    print!("{}", ask_text(agent, "list", "", "")?);
    Ok(())
}

fn get(agent: &str, name: &str, field: &str) -> Result<(), String> {
    println!("{}", ask_text(agent, "get", name, field)?);
    Ok(())
}

fn attachment(agent: &str, name: &str, file: &str) -> Result<(), String> {
    io::stdout().write_all(&ask(agent, "attachment", name, file)?).map_err(|e| e.to_string())
}

fn env_vars(agent: &str, name: &str) -> Result<(), String> {
    print!("{}", ask_text(agent, "env", name, "")?);
    Ok(())
}

fn ssh(agent: &str, name: &str, command: &[&str]) -> Result<(), String> {
    let v: Value = serde_json::from_str(&ask_text(agent, "ssh", name, "")?).map_err(|e| e.to_string())?;
    let f = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let s = Ssh { host: f("host"), port: f("port"), user: f("user"), key: kdbx::b64_decode(&f("key")).unwrap_or_default() };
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
        "list_secrets" => ask_text(agent, "list", "", ""),
        "get_secret" => {
            let field = Some(s("field")).filter(|f| !f.is_empty()).unwrap_or_else(|| "Password".into());
            ask_text(agent, "get", &name, &field)
        }
        "get_env" => ask_text(agent, "env", &name, ""),
        "get_attachment" => {
            let data = ask(agent, "attachment", &name, &s("file"))?;
            Ok(String::from_utf8(data.clone()).unwrap_or_else(|_| format!("base64:{}", kdbx::b64_encode(&data))))
        }
        "ssh_info" => ask_text(agent, "ssh_info", &name, ""),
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
