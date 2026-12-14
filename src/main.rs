#![windows_subsystem = "windows"]

mod network;
mod panel;
mod session;
mod storage;
mod taskbar;
mod widget;

fn main() {
    taskbar::run();
}
