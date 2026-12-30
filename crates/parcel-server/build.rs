//! The server shows two tiny pages itself. Their texts come from the languages of the interface,
//! so that a new language needs nothing but its file.

use std::fmt::Write;
use std::path::Path;

/// Keys under `login.` in `ui/src/lib/i18n/locales/*.json`.
const TEXTS: [&str; 6] = ["returned_title", "returned_text", "refused_title", "refused_text", "address_title", "address_text"];

fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/src/lib/i18n/locales");
    println!("cargo::rerun-if-changed={}", folder.display());

    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|end| end == "json"))
        .collect();
    files.sort();
    let read = |path: &Path| -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    };
    let english = read(&folder.join("en.json"));

    let mut code = String::from("pub struct Texts {\n    pub language: &'static str,\n");
    for name in TEXTS {
        writeln!(code, "    pub {name}: &'static str,").unwrap();
    }
    code += "}\npub const TEXTS: &[Texts] = &[\n";
    for path in files {
        let messages = read(&path);
        write!(code, "    Texts {{ language: {:?}", path.file_stem().unwrap().to_str().unwrap()).unwrap();
        for name in TEXTS {
            let key = format!("login.{name}");
            let text = messages[&key].as_str().or(english[&key].as_str()).unwrap_or_else(|| panic!("{key} is missing"));
            write!(code, ", {name}: {text:?}").unwrap();
        }
        code += " },\n";
    }
    code += "];\n";
    std::fs::write(Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("texts.rs"), code).unwrap();
}
