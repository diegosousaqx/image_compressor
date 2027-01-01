#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod diagnostics;
mod i18n;
mod settings;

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
    diagnostics::install_panic_hook();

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

    let settings = settings::AppSettings::load();
    let title = settings.locale.app_title().to_owned();

    eframe::run_native(
        &title,
        options,
        Box::new(move |_| Ok(Box::new(app::App::new(settings)))),
    )
}
