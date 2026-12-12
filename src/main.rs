mod app;

fn main() -> eframe::Result {
    eframe::run_native(
        "Compressor de imagens",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(app::App::default()))),
    )
}
