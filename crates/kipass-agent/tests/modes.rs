//! End to end: a generated agents' database, the real binary, both modes.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use kdbx::{CompositeKey, Database, Field};

struct Env {
    dir: std::path::PathBuf,
}

impl Env {
    fn cmd(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_kipass-agent"));
        c.args(args)
            .env("HOME", &self.dir)
            .env("XDG_CONFIG_HOME", self.dir.join("cfg"))
            .env("XDG_STATE_HOME", self.dir.join("state"))
            .env("XDG_RUNTIME_DIR", self.dir.join("run"))
            .env("KIPASS_AGENT", "tester");
        c
    }

    fn run(&self, args: &[&str], stdin: &str) -> (bool, String) {
        let mut child = self.cmd(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// Average time of `get` over several runs.
    fn timed_get(&self) -> (String, Duration) {
        let t = Instant::now();
        let mut last = String::new();
        for _ in 0..10 {
            last = self.run(&["get", "web"], "").1;
        }
        (last, t.elapsed() / 10)
    }
}

fn write_db(path: &Path, code: &str, password: &str) {
    let key = CompositeKey::new(Some(code), None).unwrap();
    // The code is fixed here, so build the database by hand with the same light key derivation.
    let mut db = Database::new(4, "Agents");
    db.set_argon2_cost(1 << 20, 1);
    let root = db.root_group().unwrap().uuid;
    let mut e = db.new_entry();
    e.fields = vec![Field { key: "Title".into(), value: "web".into(), protected: false }, Field { key: "Password".into(), value: password.into(), protected: true }];
    db.add_entry(&root, &e, 0).unwrap();
    db.save_to(&key, path).unwrap();
}

#[test]
fn file_and_memory_modes() {
    let dir = std::env::temp_dir().join(format!("kipass-agent-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("run")).unwrap();
    let env = Env { dir: dir.clone() };
    let file = dir.join("agents.kdbx");
    let code = "kp-test1-test2-test3-test4";
    write_db(&file, code, "s3cret");
    let f = file.to_str().unwrap();

    assert!(!env.run(&["setup", f], "kp-wrong\n").0, "a wrong code is refused");
    assert!(env.run(&["setup", f], &format!("{code}\n")).0);
    let (v, t) = env.timed_get();
    assert_eq!(v, "s3cret");
    eprintln!("get, file mode: {t:?}");

    assert!(env.run(&["setup", f, "--mode", "memory"], &format!("{code}\n")).0);
    assert_eq!(env.run(&["get", "web"], "").1, "s3cret", "no server yet: falls back to the file");
    let mut server = env.cmd(&["serve"]).stdin(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let sock = dir.join("run/kipass-agent/server.sock");
    for _ in 0..100 {
        if sock.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let (v, t) = env.timed_get();
    assert_eq!(v, "s3cret");
    eprintln!("get, memory mode: {t:?}");

    // The file changes: the server reopens it.
    write_db(&file, code, "changed-password");
    assert_eq!(env.run(&["get", "web"], "").1, "changed-password");
    assert!(!env.run(&["get", "nothing"], "").0);

    assert!(env.run(&["stop"], "").0);
    assert!(server.wait().unwrap().success());
    assert!(!sock.exists());
    assert_eq!(env.run(&["get", "web"], "").1, "changed-password", "stopped: back to the file");

    let log = std::fs::read_to_string(dir.join("state/kipass-agent/access.log")).unwrap();
    assert!(log.lines().all(|l| l.split('\t').nth(1) == Some("tester")));
    assert!(log.contains("refused"));
    std::fs::remove_dir_all(&dir).ok();
}
