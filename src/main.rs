#![cfg_attr(windows, windows_subsystem = "windows")]
mod gui;
mod services;
fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap();
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_icon(icon)
        .with_decorations(false)
        .with_inner_size([1180., 760.])
        .with_min_inner_size([900., 600.])
        .with_transparent(true);
    eframe::run_native(
        "CleanUp",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|_| Ok(Box::new(gui::App::new()))),
    )
}
