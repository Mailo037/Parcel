//! Pictures that come with the mail and are shown inside its HTML.

use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use mail_parser::MessagePart;

/// All pictures of one mail together, before they are written as text.
const MAX_TOTAL: usize = 10 * 1024 * 1024;

#[derive(Default)]
pub struct Pictures<'m> {
    parts: HashMap<&'m str, MessagePart<'m>>,
    /// `data:` addresses that the HTML may use. While it is cleaned it only carries `cid:` and their number.
    urls: Vec<(Arc<str>, Option<u32>)>,
    /// What became of a part that was asked for before.
    asked: HashMap<u32, Option<usize>>,
    used: usize,
}

impl<'m> Pictures<'m> {
    pub fn new(parts: impl Iterator<Item = MessagePart<'m>>) -> Self {
        let parts = parts.filter_map(|part| Some((part.content_id()?.trim(), part))).collect();
        Self { parts, ..Default::default() }
    }

    /// Takes the picture that an `src` names and gives back what stands for it.
    pub fn take(&mut self, src: &str) -> Option<String> {
        let (scheme, rest) = src.trim().split_once(':')?;
        let number = match scheme.to_ascii_lowercase().as_str() {
            "cid" => {
                let id = rest.trim();
                let part = *self.parts.get(id).or_else(|| self.parts.get(decoded(id).as_str()))?;
                match self.asked.get(&part.id()) {
                    Some(known) => (*known)?,
                    None => {
                        let fits = part.decoded_len() <= MAX_TOTAL - self.used;
                        let number = if fits { self.add(&part.decoded(), Some(part.id())) } else { None };
                        self.asked.insert(part.id(), number);
                        number?
                    }
                }
            }
            "data" => {
                let (kind, data) = rest.split_once(',')?;
                if !kind.to_ascii_lowercase().ends_with(";base64") {
                    return None;
                }
                let data: String = decoded(data).split_ascii_whitespace().collect();
                self.add(&BASE64_STANDARD.decode(data).ok()?, None)?
            }
            _ => return None,
        };
        // Counts every use, because each one is written out.
        self.used += self.urls[number].0.len() / 4 * 3;
        (self.used <= MAX_TOTAL).then(|| format!("cid:{number}")).or_else(|| {
            self.used = MAX_TOTAL;
            None
        })
    }

    fn add(&mut self, bytes: &[u8], part: Option<u32>) -> Option<usize> {
        let mime = raster_type(bytes)?;
        self.urls.push((format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes)).into(), part));
        Some(self.urls.len() - 1)
    }

    /// The `data:` addresses by their number.
    pub fn urls(&self) -> Vec<Arc<str>> {
        self.urls.iter().map(|(url, _)| url.clone()).collect()
    }

    /// The part behind `cid:` and a number, if it is one and not a picture that is written in the HTML itself.
    pub fn part(&self, src: &str) -> Option<u32> {
        self.urls.get(number(src)?)?.1
    }
}

pub fn number(src: &str) -> Option<usize> {
    src.strip_prefix("cid:")?.parse().ok()
}

/// The type by the first bytes, whatever the mail says. SVG can carry scripts and is no raster picture.
fn raster_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f', ..] => Some("image/avif"),
        [b'B', b'M', _, _, _, _, 0, 0, 0, 0, ..] => Some("image/bmp"),
        _ => None,
    }
}

/// Resolves `%40` and the like.
pub fn decoded(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, tail @ ..] = rest {
        let code = match rest {
            [b'%', a, b, ..] => (*a as char).to_digit(16).zip((*b as char).to_digit(16)),
            _ => None,
        };
        match code {
            Some((a, b)) => {
                bytes.push((a * 16 + b) as u8);
                rest = &rest[3..];
            }
            None => {
                bytes.push(*first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
