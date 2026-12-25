#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod icons;
mod save_core;

use eframe::egui;
use std::sync::Arc;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app_icon.png");

fn load_window_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory_with_format(APP_ICON_PNG, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("NFS Heat — Save Manager & Launcher")
        .with_inner_size([960.0, 600.0])
        .with_min_inner_size([760.0, 540.0]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "NFS Heat Save Manager",
        options,
        Box::new(|cc| Ok(Box::new(app::HeatManagerApp::new(cc)))),
    )
}
