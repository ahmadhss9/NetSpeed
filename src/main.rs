#![windows_subsystem = "windows"]

mod taskbar;
mod widget;

fn main() {
    taskbar::run();
}
