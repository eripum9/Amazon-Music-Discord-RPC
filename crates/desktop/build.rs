// MIT License - Copyright (c) 2026 eripum9
use image::codecs::ico::{IcoEncoder, IcoFrame};
use resvg::{tiny_skia, usvg};
use std::{env, fs::File, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=../../assets/echo.svg");
    let tree = usvg::Tree::from_data(
        include_bytes!("../../assets/echo.svg"),
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .unwrap();
    let icon = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("echo.ico");
    let frames = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256].map(|size| {
        let mut pixels = tiny_skia::Pixmap::new(size, size).unwrap();
        let scale = size as f32 / tree.size().width();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pixels.as_mut(),
        );
        let png = pixels.encode_png().unwrap();
        if size == 96 {
            std::fs::write(icon.with_file_name("echo.png"), &png).unwrap();
        }
        IcoFrame::with_encoded(png, size, size, image::ExtendedColorType::Rgba8).unwrap()
    });
    IcoEncoder::new(File::create(&icon).unwrap())
        .encode_images(&frames)
        .unwrap();
    winresource::WindowsResource::new()
        .set_icon(icon.to_str().unwrap())
        .set("ProductName", "Amazon Music RPC")
        .set("FileDescription", "Amazon Music RPC")
        .set("CompanyName", "PumpgunStudios")
        .compile()
        .expect("Windows resource compilation failed");
}
