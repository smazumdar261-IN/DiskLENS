mod actions;
mod app;
mod diagnostics;
mod duplicates;
mod export;
mod history;
mod manage;
mod metadata;
mod models;
mod scanner;
mod settings;
mod theme;
mod treemap;
mod ui;

pub use ui::layout;

use app::DiskLensApp;
use eframe::egui::{IconData, Vec2, ViewportBuilder};

const ICON_BYTES: &[u8] = include_bytes!("../assets/icon.png");

fn load_app_icon() -> Option<IconData> {
    if let Ok(image) = image::load_from_memory(ICON_BYTES) {
        let rgba = image.to_rgba8();
        let (width, height) = rgba.dimensions();
        Some(IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        })
    } else {
        None
    }
}

fn main() -> eframe::Result<()> {
    let win_w = std::env::var("DISKLENS_WINDOW_WIDTH")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(1280.0);
    let win_h = std::env::var("DISKLENS_WINDOW_HEIGHT")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(820.0);

    let mut viewport = ViewportBuilder::default()
        .with_title("DiskLENS - Disk Space Analyzer")
        .with_app_id("com.disklens.analyzer")
        .with_inner_size(Vec2::new(win_w, win_h))
        .with_min_inner_size(Vec2::new(480.0, 400.0))
        .with_transparent(true)
        .with_active(true);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "DiskLENS",
        native_options,
        Box::new(|cc| Ok(Box::new(DiskLensApp::new(cc)))),
    )
}
