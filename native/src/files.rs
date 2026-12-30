//! Saving files from mails. Their names come from strangers.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// In bytes. Systems allow 255, and Windows counts the folder too. This leaves room for a number.
const LONGEST: usize = 180;
/// Endings that are longer than this are part of the name.
const LONGEST_END: usize = 20;

/// Writes the file and never over one that is there already. Makes the folder when it is missing.
pub fn save(folder: &Path, wanted: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let (mut file, path) = create(folder, &clean(wanted))?;
    if let Err(error) = file.write_all(bytes) {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    #[cfg(windows)]
    mark_as_foreign(&path);
    Ok(path)
}

fn create(folder: &Path, name: &str) -> std::io::Result<(File, PathBuf)> {
    let (stem, end) = split(name);
    let mut number = 1;
    loop {
        let path = folder.join(if number == 1 { name.to_owned() } else { format!("{stem} ({number}){end}") });
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((file, path)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

/// Windows then warns before it runs a program from a mail, and Office opens documents without macros.
#[cfg(windows)]
fn mark_as_foreign(path: &Path) {
    let mut mark = path.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    // Some drives cannot keep the mark. The file is saved all the same.
    let _ = std::fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n");
}

/// A name that every system accepts and that stays inside the folder.
pub fn clean(wanted: &str) -> String {
    let last = wanted.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = last.chars().filter(|&c| !c.is_control() && !r#"<>:"|?*"#.contains(c) && !turns_around(c)).collect();
    let name = name.trim_matches(['.', ' ']);
    let (stem, end) = split(name);
    let stem = shorten(stem, LONGEST - end.len()).trim_end_matches(['.', ' ']);
    match stem {
        "" => "file".into(),
        stem if reserved(stem) => format!("_{stem}{end}"),
        stem => format!("{stem}{end}"),
    }
}

/// `report.pdf` is `report` and `.pdf`.
fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 && name.len() - dot <= LONGEST_END => name.split_at(dot),
        _ => (name, ""),
    }
}

/// These characters change the reading direction, so that `exe` could look like `pdf`.
fn turns_around(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Windows keeps these for devices, with any ending.
fn reserved(stem: &str) -> bool {
    let name = stem.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    match name.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" => true,
        _ => {
            let number = name.strip_prefix("COM").or_else(|| name.strip_prefix("LPT")).unwrap_or_default();
            let mut digits = number.chars();
            matches!((digits.next(), digits.next()), (Some('0'..='9' | '¹' | '²' | '³'), None))
        }
    }
}

fn shorten(text: &str, longest: usize) -> &str {
    &text[..text.floor_char_boundary(longest)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_strangers_stay_inside_the_folder() {
        for (wanted, name) in [
            ("report.pdf", "report.pdf"),
            ("../../evil.txt", "evil.txt"),
            (r"C:\Windows\a.dll", "a.dll"),
            ("a:b?.pdf", "ab.pdf"),
            ("line\r\nbreak.txt", "linebreak.txt"),
            (".profile", "profile"),
            ("..", "file"),
            ("", "file"),
            ("folder/", "file"),
            ("dots.txt. . ", "dots.txt"),
            ("space .txt", "space.txt"),
            ("invoice\u{202e}fdp.exe", "invoicefdp.exe"),
            ("Überweisung 日本.pdf", "Überweisung 日本.pdf"),
        ] {
            assert_eq!(clean(wanted), name, "{wanted:?}");
        }
    }

    #[test]
    fn device_names_of_windows_are_not_used() {
        for (wanted, name) in [
            ("CON", "_CON"),
            ("nul.txt", "_nul.txt"),
            ("Aux.tar.gz", "_Aux.tar.gz"),
            ("COM1.log", "_COM1.log"),
            ("lpt³", "_lpt³"),
            ("con .txt", "_con.txt"),
            ("COM10.log", "COM10.log"),
            ("COM.log", "COM.log"),
            ("console.log", "console.log"),
        ] {
            assert_eq!(clean(wanted), name, "{wanted:?}");
        }
    }

    #[test]
    fn long_names_keep_their_ending() {
        let name = clean(&format!("{}.pdf", "ä".repeat(400)));
        assert!(name.ends_with("ä.pdf") && name.len() <= LONGEST, "{name}");
        // Something behind the last dot that is no ending gets cut as well.
        assert_eq!(clean(&format!("a.{}", "b".repeat(400))).len(), LONGEST);
    }

    #[test]
    fn a_file_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let name = |path: PathBuf| path.file_name().unwrap().to_str().unwrap().to_owned();
        for (bytes, saved) in [("one", "a.tar.gz"), ("two", "a.tar (2).gz"), ("three", "a.tar (3).gz")] {
            assert_eq!(name(save(dir.path(), "a.tar.gz", bytes.as_bytes()).unwrap()), saved);
            assert_eq!(std::fs::read_to_string(dir.path().join(saved)).unwrap(), bytes);
        }
        assert!(save(&dir.path().join("missing"), "a", b"").unwrap().exists());
        assert!(save(&dir.path().join("a.tar.gz"), "a", b"").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn windows_knows_that_the_file_is_foreign() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), "setup.exe", b"").unwrap();
        let mark = std::fs::read_to_string(dir.path().join("setup.exe:Zone.Identifier")).unwrap();
        assert!(mark.contains("ZoneId=3"));
    }
}
