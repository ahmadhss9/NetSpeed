use crate::{
    config::{self, CONFIG, wide},
    network::MONITOR,
    panel, settings, taskbar,
};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    w,
};

pub const MESSAGE: u32 = WM_APP + 4;
const STATS: usize = 100;
const SETTINGS: usize = 101;
const POSITION: usize = 102;
const SESSION: usize = 103;
const STARTUP: usize = 104;
const PAUSE: usize = 105;
const ABOUT: usize = 106;
const EXIT: usize = 107;
const ADAPTER: usize = 1000;
const ICON_ID: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

thread_local! {
    static ICON: Cell<HICON> = const { Cell::new(null_mut()) };
}

pub fn install(hwnd: HWND) -> bool {
    let icon = ICON.get();
    let icon = if icon.is_null() {
        let mut image = include_bytes!("../assets/netspeed.ico")[22..].to_vec();
        let icon = unsafe {
            CreateIconFromResourceEx(
                image.as_mut_ptr(),
                image.len() as u32,
                1,
                0x00030000,
                16,
                16,
                LR_DEFAULTCOLOR,
            )
        };
        ICON.set(icon);
        icon
    } else {
        icon
    };

    let mut data = data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = MESSAGE;
    data.hIcon = if icon.is_null() {
        unsafe { LoadIconW(null_mut(), IDI_APPLICATION) }
    } else {
        icon
    };
    for (target, character) in data.szTip.iter_mut().zip("NetSpeed".encode_utf16()) {
        *target = character;
    }
    unsafe {
        if Shell_NotifyIconW(NIM_ADD, &data) == 0 && Shell_NotifyIconW(NIM_MODIFY, &data) == 0 {
            return false;
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &data);
        true
    }
}

pub fn remove(hwnd: HWND) {
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
        let icon = ICON.replace(null_mut());
        if !icon.is_null() {
            DestroyIcon(icon);
        }
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        ..Default::default()
    }
}

pub fn notify(hwnd: HWND, wp: usize, lp: isize) {
    let widget = taskbar::visible_widget();
    match (lp as u32) & 0xffff {
        NIN_SELECT | NIN_KEYSELECT => panel::toggle(hwnd, widget),
        WM_CONTEXTMENU => {
            let point = POINT {
                x: wp as i16 as i32,
                y: (wp >> 16) as i16 as i32,
            };
            menu(hwnd, point);
        }
        _ => {}
    }
}

pub fn menu(hwnd: HWND, point: POINT) {
    let (selected, paused) = CONFIG.with_borrow(|c| (c.adapter.clone(), c.paused));
    let adapters = MONITOR.with_borrow(|m| m.adapters.clone());
    let options = unsafe { CreatePopupMenu() };
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() || options.is_null() {
        if !options.is_null() {
            unsafe { DestroyMenu(options) };
        }
        if !menu.is_null() {
            unsafe { DestroyMenu(menu) };
        }
        return;
    }
    unsafe {
        append(menu, STATS, "Open Statistics", false);
        append(menu, SETTINGS, "Open Settings", false);
        append(options, ADAPTER, "Automatic", selected.is_none());
        for (i, adapter) in adapters.iter().enumerate() {
            append(
                options,
                ADAPTER + i + 1,
                &adapter.name.replace('&', "&&"),
                selected.as_ref() == Some(&adapter.id),
            );
        }
        if AppendMenuW(
            menu,
            MF_POPUP,
            options as usize,
            w!("Select Network Adapter"),
        ) == 0
        {
            DestroyMenu(options);
        }
        append(menu, POSITION, "Reset Widget Position", false);
        append(menu, SESSION, "Reset Session Statistics", false);
        append(
            menu,
            STARTUP,
            "Start with Windows",
            config::startup_enabled(),
        );
        append(
            menu,
            PAUSE,
            if paused {
                "Resume Monitoring"
            } else {
                "Pause Monitoring"
            },
            false,
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
        append(menu, ABOUT, "About NetSpeed", false);
        append(menu, EXIT, "Exit", false);
        SetForegroundWindow(hwnd);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            hwnd,
            null_mut(),
        ) as usize;
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        match choice {
            STATS => panel::open(hwnd, taskbar::visible_widget()),
            SETTINGS => settings::open(hwnd),
            POSITION => taskbar::reset_position(),
            SESSION => panel::request_reset(hwnd, taskbar::visible_widget()),
            STARTUP => {
                if let Err(error) = config::set_startup(!config::startup_enabled()) {
                    show_error(hwnd, &format!("Could not change Windows startup. {error}"));
                }
            }
            PAUSE => change(hwnd, |config| config.paused = !config.paused),
            ABOUT => {
                let summary = wide(
                    concat!(
                        "NetSpeed ",
                        env!("CARGO_PKG_VERSION"),
                        "\nNative Windows taskbar network monitor."
                    )
                    .as_ref(),
                );
                MessageBoxW(
                    hwnd,
                    summary.as_ptr(),
                    w!("About NetSpeed"),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
            EXIT => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            ADAPTER => change(hwnd, |config| config.adapter = None),
            n if n > ADAPTER => {
                if let Some(adapter) = adapters.get(n - ADAPTER - 1) {
                    change(hwnd, |config| config.adapter = Some(adapter.id.clone()));
                }
            }
            _ => {}
        }
    }
}

fn change(hwnd: HWND, update: impl FnOnce(&mut config::Config)) {
    let mut config = CONFIG.with_borrow(Clone::clone);
    update(&mut config);
    match config.save() {
        Ok(()) => {
            CONFIG.with_borrow_mut(|current| *current = config);
            unsafe { PostMessageW(hwnd, settings::APPLY, 0, 0) };
        }
        Err(error) => show_error(hwnd, &format!("Could not save settings. {error}")),
    }
}

fn show_error(hwnd: HWND, message: &str) {
    let message = wide(message.as_ref());
    unsafe { MessageBoxW(hwnd, message.as_ptr(), w!("NetSpeed"), MB_OK | MB_ICONERROR) };
}

unsafe fn append(menu: HMENU, id: usize, caption: &str, checked: bool) {
    let caption = wide(caption.as_ref());
    unsafe {
        AppendMenuW(
            menu,
            MF_STRING | if checked { MF_CHECKED } else { 0 },
            id,
            caption.as_ptr(),
        );
    }
}
