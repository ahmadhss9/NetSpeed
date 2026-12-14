#![windows_subsystem = "windows"]

mod config;
mod network;
mod panel;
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
