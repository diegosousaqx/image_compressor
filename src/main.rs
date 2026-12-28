#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;

const WINDOW_ICON_PNG: &[u8] = include_bytes!("../assets/app_icon.ico");

fn load_window_icon() -> Option<eframe::egui::IconData> {
    let image = image::load_from_memory(WINDOW_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([760.0, 520.0]);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Compressor de Imagens",
        options,
        Box::new(|_| Ok(Box::new(app::App::default()))),
    )
}
