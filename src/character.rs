//! The one thing everybody may change: Luobobu the carrot, together with the glow stick. A picture in the
//! `character` folder takes their place.
use crate::platform;
use std::{collections::hash_map::DefaultHasher, fs, hash::{Hash, Hasher}, path::PathBuf, process::Command, time::UNIX_EPOCH};

const LARGEST: u64 = 30 << 20;
const NOTE: &str = "把一张图片放进这个文件夹，萝卜卜就会换成它，手边的荧光棒也一起换掉。\r\n\
\r\n\
- 最好是透明背景的 PNG，站着的、完整的形象，高 500 到 1000 像素\r\n\
- 想让它也拿着东西，就把东西一起画在图片里\r\n\
- 普通照片也可以，会变成一张小卡片\r\n\
- 放了几张图，就用按名字排的第一张\r\n\
- 把图片拿走，萝卜卜就回来\r\n\
- 请只用你自己有权使用的图片\r\n\
\r\n\
Put a picture into this folder and it takes the place of Luobobu and the glow stick. A PNG with a clear background works best.\r\n\
Take the picture away and Luobobu comes back. Please use only pictures you have the right to use.\r\n";

fn folder() -> Option<PathBuf> {
    platform::settings_dir().map(|d| d.join("character"))
}

fn is_picture(name: &str) -> bool {
    let ending = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    !name.starts_with('.') && matches!(ending.as_deref(), Some("png" | "webp" | "jpg" | "jpeg"))
}

/// The first picture of the folder by name, and a number that changes with it.
fn find() -> Option<(PathBuf, u32)> {
    let mut files: Vec<_> = fs::read_dir(folder()?).ok()?.flatten().filter(|f| is_picture(&f.file_name().to_string_lossy())).collect();
    files.sort_by_key(|f| f.file_name());
    files.into_iter().find_map(|f| {
        let m = f.metadata().ok().filter(|m| m.is_file() && (1..=LARGEST).contains(&m.len()))?;
        let mut h = DefaultHasher::new();
        let time = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis());
        (f.file_name(), m.len(), time).hash(&mut h);
        Some((f.path(), h.finish() as u32 | 1))
    })
}

/// 0 while the folder holds no picture.
pub fn stamp() -> u32 {
    find().map_or(0, |f| f.1)
}

pub fn read() -> Option<Vec<u8>> {
    fs::read(find()?.0).ok()
}

pub fn mime(picture: &[u8]) -> &'static str {
    match picture {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, ..] => "image/jpeg",
        [b'R', b'I', b'F', b'F', ..] => "image/webp",
        _ => "application/octet-stream",
    }
}

/// Shows the folder, so that a picture can be dropped into it.
pub fn show_folder() {
    let Some(dir) = folder() else { return };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let note = dir.join("说明 Read me.txt");
    if !note.exists() {
        fs::write(note, format!("\u{feff}{NOTE}")).ok();
    }
    Command::new(if cfg!(windows) { "explorer" } else { "open" }).arg(dir).spawn().ok();
}

#[cfg(test)]
mod tests {
    use super::is_picture;

    #[test]
    fn only_pictures_count() {
        assert!(is_picture("me.png") && is_picture("我.JPG") && is_picture("a.b.webp"));
        assert!(!is_picture("说明 Read me.txt") && !is_picture("png") && !is_picture(".DS_Store") && !is_picture("._me.png") && !is_picture("me.svg"));
    }
}
