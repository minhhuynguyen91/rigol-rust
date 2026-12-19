#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clock;
mod serial;
mod types;
mod ui;

use eframe::egui;
use ui::RigolApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([500.0, 400.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Rigol DP700 Control",
        options,
        Box::new(|_cc| Ok(Box::new(RigolApp::new()))),
    )
}
