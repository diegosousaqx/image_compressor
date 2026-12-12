fn main() {
    println!("cargo:rerun-if-changed=assets/image_compressor_128.png");

    #[cfg(windows)]
    {
        use std::{env, fs, path::PathBuf};

        let png = fs::read("assets/image_compressor_128.png")
            .expect("assets/image_compressor_128.png must exist");
        let len = u32::try_from(png.len()).expect("icon PNG too large");

        // Standard Windows ICO header wrapping a single 128x128 PNG image
        let mut ico = Vec::with_capacity(22 + png.len());
        ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
        ico.extend_from_slice(&[128, 128, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&len.to_le_bytes());
        ico.extend_from_slice(&22u32.to_le_bytes());
        ico.extend_from_slice(&png);

        let ico_path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("app.ico");
        fs::write(&ico_path, ico).expect("failed to write app.ico");

        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().unwrap());
        res.compile()
            .expect("failed to compile Windows icon resource");
    }
}
