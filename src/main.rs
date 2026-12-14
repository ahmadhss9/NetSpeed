#![windows_subsystem = "windows"]

mod config;
mod draw;
mod network;
mod panel;
mod panel_view;
mod session;
mod settings;
mod storage;
mod taskbar;
mod tray;
mod tray_bounds;
mod widget;

fn main() {
    taskbar::run();
}
