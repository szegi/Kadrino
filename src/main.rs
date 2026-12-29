#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    kadrino::app::theme::ask_about_motion();
    let open = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .filter(|p| p.exists());
    let icon = kadrino::render::thumb(include_str!("../assets/icon.svg"), 128.0)
        .map(|p| kadrino::render::to_image(&p).to_rgba8());
    let icon = icon
        .map(|i| egui::IconData {
            width: i.width(),
            height: i.height(),
            rgba: i.into_raw(),
        })
        .unwrap_or_default();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_title("Kadrino")
            .with_app_id("kadrino")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([980.0, 620.0]),
        // The program reads the clipboard itself (src/app/paste.rs).
        clipboard_shortcuts: false,
        ..Default::default()
    };
    eframe::run_native(
        "Kadrino",
        opts,
        Box::new(move |cc| Ok(Box::new(kadrino::app::App::new(&cc.egui_ctx, open)))),
    )
}
