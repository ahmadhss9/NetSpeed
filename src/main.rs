#![windows_subsystem = "windows"]

mod network;
mod taskbar;
mod widget;

fn main() {
    taskbar::run();
}
