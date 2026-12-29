#![cfg_attr(windows, windows_subsystem = "windows")]
mod gui;
mod retention;
mod services;
fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap();
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_icon(icon)
        .with_decorations(false)
        .with_inner_size([1180., 760.])
        .with_min_inner_size([900., 600.])
        .with_transparent(true);
    let app = gui::App::new();
    #[cfg(windows)]
    let (app, viewport) = {
        let mut a = app;
        let Some(v) = a.native_options(viewport) else {
            return Ok(());
        };
        (a, v)
    };
    eframe::run_native(
        "CleanUp",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|_| Ok(Box::new(app))),
    )
}
