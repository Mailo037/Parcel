//! Whether a new version really comes from the makers of Parcel. `SHA256SUMS.txt` of a release holds the hashes of its
//! files and ends with a signature (Ed25519), which `scripts/sign.mjs` writes. So changing the files of a release is not
//! enough to bring something else onto the devices. The version is signed too, or an old one could pose as new.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use ring::signature::{ED25519, UnparsedPublicKey};

/// The name of the signed list among the files of a release.
pub const LIST: &str = "SHA256SUMS.txt";
/// The list has a line for each file and is never larger.
pub const LARGEST: usize = 64 * 1024;
/// The line behind everything that is signed. `sha256sum -c` skips lines that begin with `#`.
const SIGNATURE: &str = "# Signature: ";

/// The public keys that count, one in each line of `keys.pub`. Without any, Parcel cannot check signatures.
pub fn keys() -> Vec<Vec<u8>> {
    read_keys(include_str!("keys.pub"))
}

fn read_keys(text: &str) -> Vec<Vec<u8>> {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'));
    // A line that is no key must not switch the check off, so it stays as a key that nothing fits.
    lines.map(|line| BASE64_STANDARD.decode(line).unwrap_or_default()).collect()
}

/// The hash of the file `name` of this version, from a list that one of the keys signed. The error is for the log.
pub fn hash(list: &str, keys: &[Vec<u8>], version: &str, name: &str) -> Result<String, &'static str> {
    let start = list.rfind(SIGNATURE).ok_or("the list of hashes is not signed")?;
    let (signed, signature) = list.split_at(start);
    let signature =
        BASE64_STANDARD.decode(signature[SIGNATURE.len()..].trim()).map_err(|_| "the signature of the hashes is damaged")?;
    if !keys.iter().any(|key| UnparsedPublicKey::new(&ED25519, key).verify(signed.as_bytes(), &signature).is_ok()) {
        return Err("the signature of the hashes is not from Parcel");
    }
    if signed.lines().next().and_then(|line| line.strip_prefix("# Parcel ")) != Some(version) {
        return Err("the hashes belong to another version");
    }
    let found = signed.lines().filter_map(|line| line.split_once("  ")).find(|(_, file)| *file == name);
    found.map(|(hash, _)| hash.to_owned()).ok_or("the list of hashes does not know the file")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written by `scripts/sign.mjs` with a key for this test, so that both sides agree.
    const SIGNED: &str = include_str!("signed.txt");
    const KEY: &str = "XihozX+lRw1hhmw/cXsxsRwJs0p/4UEVZFDEmnuXQAM=";
    const NAME: &str = "Parcel_9.9.9_universal.apk";

    #[test]
    fn the_signed_hash_counts() {
        let keys = read_keys(KEY);
        let hash = hash(SIGNED, &keys, "9.9.9", NAME).unwrap();
        // `printf parcel | sha256sum`
        assert_eq!(hash, "550a49ead28c8f626c7026d5fad7b537003546386755f06a410a55a76055be87");
    }

    #[test]
    fn everything_else_is_refused() {
        let keys = read_keys(KEY);
        assert!(hash(SIGNED, &keys, "10.0.0", NAME).is_err(), "an old version poses as a new one");
        assert!(hash(SIGNED, &keys, "9.9.9", "Parcel.apk").is_err(), "a file that is not in the list");
        assert!(hash(&SIGNED.replace("9.9.9", "10.0.0"), &keys, "10.0.0", "Parcel_10.0.0_universal.apk").is_err());
        assert!(hash(&SIGNED[..SIGNED.find(SIGNATURE).unwrap()], &keys, "9.9.9", NAME).is_err(), "no signature");
        let more = format!("{SIGNED}0000  other.apk\n");
        assert!(hash(&more, &keys, "9.9.9", "other.apk").is_err(), "a line behind the signature");
        assert!(hash(SIGNED, &read_keys("AAAAC3NzaC1lZDI1NTE5AAAAIAAAAAAAAAAAAAAAAAA="), "9.9.9", NAME).is_err());
        assert!(hash(SIGNED, &read_keys("no key"), "9.9.9", NAME).is_err());
        assert!(hash(SIGNED, &[], "9.9.9", NAME).is_err());
    }

    #[test]
    fn keys_are_read_line_by_line() {
        assert!(read_keys("# Only words\n\n").is_empty());
        assert_eq!(read_keys(&format!("# Old and new\n{KEY}\r\n{KEY}\n")).len(), 2);
        assert!(keys().iter().all(|key| key.len() == 32), "every line of keys.pub is a key");
    }
}
