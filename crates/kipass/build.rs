// Embeds the KeePass icons (data/client, data/icons) into the program as byte arrays.
use std::{env, fs, path::Path};

fn main() {
    let data = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("data");
    let mut out = String::new();
    for (dir, name) in [("client", "CLIENT"), ("icons", "TOOLBAR")] {
        let mut files: Vec<String> = fs::read_dir(data.join(dir)).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        files.sort();
        out += &format!("pub const {name}: &[(&str, &[u8])] = &[\n");
        for f in files {
            out += &format!("    ({:?}, include_bytes!({:?})),\n", f.trim_end_matches(".png"), data.join(dir).join(&f).display().to_string());
        }
        out += "];\n";
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("icons.rs"), out).unwrap();
    println!("cargo:rerun-if-changed=data");
}
