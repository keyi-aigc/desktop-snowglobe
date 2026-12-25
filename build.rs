use std::{env, fs, path::Path};

fn main() {
    // An official build can carry its own scene: SCENE_PACK=path/to/scene.pack cargo build --release
    println!("cargo:rerun-if-env-changed=SCENE_PACK");
    println!("cargo:rerun-if-env-changed=SCENE_KEY");
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("embedded.pack");
    let pack = match env::var("SCENE_PACK") {
        Ok(p) if !p.is_empty() => {
            println!("cargo:rerun-if-changed={p}");
            fs::read(&p).expect("SCENE_PACK could not be read")
        }
        _ => Vec::new(),
    };
    fs::write(&out, &pack).unwrap();
    // The key never lies in the program as text: it is mixed with the end of the pack.
    let hex = env::var("SCENE_KEY").unwrap_or_default();
    let mut key = [0u8; 32];
    if !pack.is_empty() {
        assert!(hex.len() == 64 && hex.is_ascii(), "SCENE_KEY must be 64 hex digits");
        for (i, b) in key.iter_mut().enumerate() {
            *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("SCENE_KEY must be 64 hex digits") ^ pack[pack.len() - 1 - i * 7];
        }
    }
    fs::write(out.with_file_name("key.bin"), key).unwrap();
    #[cfg(windows)]
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        // layered child windows only work when the program says it knows Windows 8 and later
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set("ProductName", "Desktop Snowglobe")
            .set("FileDescription", "Desktop Snowglobe")
            .set_manifest(include_str!("assets/app.manifest"))
            .compile()
            .unwrap();
    }
}
