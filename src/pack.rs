//! A scene is a small web page. A finished download carries one in an encrypted pack; without it the sample scene is shown.
use std::{borrow::Cow, collections::HashMap};

const MAGIC: &[u8; 8] = b"GLOBEPK1";
static EMBEDDED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded.pack"));
static SAMPLE: &str = include_str!("../scene/index.html");

pub enum Scene {
    Packed(HashMap<String, Vec<u8>>),
    Sample,
}

impl Scene {
    pub fn find() -> Scene {
        unpack(EMBEDDED).map_or(Scene::Sample, Scene::Packed)
    }

    pub fn get(&self, path: &str) -> Option<Cow<'static, [u8]>> {
        let name = path.trim_start_matches('/');
        let name = if name.is_empty() { "index.html" } else { name };
        match self {
            Scene::Packed(files) => files.get(name).cloned().map(Cow::Owned),
            Scene::Sample => (name == "index.html").then_some(Cow::Borrowed(SAMPLE.as_bytes())),
        }
    }
}

pub fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "wasm" => "application/wasm",
        "bin" => "application/octet-stream",
        _ => "text/html; charset=utf-8",
    }
}

/// 32 bytes, mixed with the end of the pack by build.rs
fn key(pack: &[u8]) -> Option<[u8; 32]> {
    let mut k = *include_bytes!(concat!(env!("OUT_DIR"), "/key.bin"));
    for (i, b) in k.iter_mut().enumerate() {
        *b ^= pack.get(pack.len().checked_sub(1 + i * 7)?)?;
    }
    Some(k)
}

fn unpack(data: &[u8]) -> Option<HashMap<String, Vec<u8>>> {
    let body = data.strip_prefix(MAGIC)?;
    let (nonce, body) = (body.get(..12)?, body.get(12..)?);
    let mut plain = body.to_vec();
    chacha20(&key(data)?, 1, nonce.try_into().ok()?, &mut plain);
    let mut at = 0usize;
    let mut take = |n: usize| {
        let s = plain.get(at..at.checked_add(n)?)?;
        at += n;
        Some(s)
    };
    if take(4)? != b"SCNE" {
        return None; // wrong key
    }
    let count = u32::from_le_bytes(take(4)?.try_into().ok()?);
    let mut files = HashMap::new();
    for _ in 0..count {
        let n = u16::from_le_bytes(take(2)?.try_into().ok()?) as usize;
        let name = String::from_utf8(take(n)?.to_vec()).ok()?;
        let len = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        files.insert(name, take(len)?.to_vec());
    }
    files.contains_key("index.html").then_some(files)
}

/// RFC 8439
fn chacha20(key: &[u8; 32], counter: u32, nonce: &[u8; 12], data: &mut [u8]) {
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let mut s = [0x61707865u32, 0x3320646e, 0x79622d32, 0x6b206574, 0, 0, 0, 0, 0, 0, 0, 0, counter, 0, 0, 0];
    for i in 0..8 {
        s[4 + i] = word(&key[i * 4..]);
    }
    for i in 0..3 {
        s[13 + i] = word(&nonce[i * 4..]);
    }
    fn quarter(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
        x[a] = x[a].wrapping_add(x[b]);
        x[d] = (x[d] ^ x[a]).rotate_left(16);
        x[c] = x[c].wrapping_add(x[d]);
        x[b] = (x[b] ^ x[c]).rotate_left(12);
        x[a] = x[a].wrapping_add(x[b]);
        x[d] = (x[d] ^ x[a]).rotate_left(8);
        x[c] = x[c].wrapping_add(x[d]);
        x[b] = (x[b] ^ x[c]).rotate_left(7);
    }
    for chunk in data.chunks_mut(64) {
        let mut x = s;
        for _ in 0..10 {
            quarter(&mut x, 0, 4, 8, 12);
            quarter(&mut x, 1, 5, 9, 13);
            quarter(&mut x, 2, 6, 10, 14);
            quarter(&mut x, 3, 7, 11, 15);
            quarter(&mut x, 0, 5, 10, 15);
            quarter(&mut x, 1, 6, 11, 12);
            quarter(&mut x, 2, 7, 8, 13);
            quarter(&mut x, 3, 4, 9, 14);
        }
        for (i, b) in chunk.iter_mut().enumerate() {
            *b ^= x[i / 4].wrapping_add(s[i / 4]).to_le_bytes()[i % 4];
        }
        s[12] = s[12].wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc8439_vector() {
        let key: [u8; 32] = std::array::from_fn(|i| i as u8);
        let nonce = [0, 0, 0, 0, 0, 0, 0, 0x4a, 0, 0, 0, 0];
        let mut text = *b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        chacha20(&key, 1, &nonce, &mut text);
        assert_eq!(text[..16], [0x6e, 0x2e, 0x35, 0x9a, 0x25, 0x68, 0xf9, 0x80, 0x41, 0xba, 0x07, 0x28, 0xdd, 0x0d, 0x69, 0x81]);
        assert_eq!(text[112..], [0x87, 0x4d]);
    }

    #[test]
    fn the_sample_has_one_file() {
        assert!(Scene::Sample.get("/").is_some() && Scene::Sample.get("/index.html").is_some());
        assert!(Scene::Sample.get("/other.js").is_none());
    }

    #[test]
    fn junk_is_not_a_pack() {
        assert!(unpack(b"").is_none());
        assert!(unpack(b"GLOBEPK1").is_none());
        assert!(unpack(&[b"GLOBEPK1".as_slice(), &[7; 400]].concat()).is_none());
    }
}
