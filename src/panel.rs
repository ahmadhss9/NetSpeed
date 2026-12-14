use crate::{
    network::{MONITOR, speed},
    session::{self, Peak, SESSION},
    taskbar,
};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*,
        },
    },
    w,
};

const RESET: usize = 100;
const PREVIOUS: usize = 101;
const WIDTH: i32 = 340;
const HEIGHT: i32 = 452;
const COLOR_BG: COLORREF = 0x001f1916;
const COLOR_TEXT: COLORREF = 0x00f7f2ee;
const COLOR_MUTED: COLORREF = 0x00bfb2a7;
const COLOR_GREEN: COLORREF = 0x0090e349;
const COLOR_BLUE: COLORREF = 0x00ffa958;

thread_local! {
    static PANEL: Cell<HWND> = const { Cell::new(null_mut()) };
    static HISTORY: Cell<bool> = const { Cell::new(false) };
    static CONFIRMING: Cell<bool> = const { Cell::new(false) };
    static FOLLOW_WIDGET: Cell<bool> = const { Cell::new(false) };
}

pub fn register() -> bool {
    unsafe {
        RegisterClassW(&WNDCLASSW {
            hInstance: GetModuleHandleW(null_mut()),
            lpszClassName: w!("NetSpeed.Statistics"),
            lpfnWndProc: Some(window_proc),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        }) != 0
    }
}

pub fn toggle(owner: HWND, anchor: HWND) {
    if visible() {
        unsafe { ShowWindow(PANEL.get(), SW_HIDE) };
        return;
    }
    open(owner, anchor);
}

pub fn open(owner: HWND, anchor: HWND) {
    unsafe {
        let mut panel = PANEL.get();
        if panel.is_null() {
            panel = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("NetSpeed.Statistics"),
                w!("NetSpeed statistics"),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                WIDTH,
                HEIGHT,
                owner,
                null_mut(),
                GetModuleHandleW(null_mut()),
                null_mut(),
            );
            if panel.is_null() {
                return;
            }
            PANEL.set(panel);
        }
        show_history(false);
        FOLLOW_WIDGET.set(!anchor.is_null());
        layout(panel, anchor, true);
        SetForegroundWindow(panel);
        refresh();
    }
}

pub fn follow(anchor: HWND) {
    if visible() && FOLLOW_WIDGET.get() {
        unsafe {
            let panel = PANEL.get();
            if anchor.is_null() {
                ShowWindow(panel, SW_HIDE);
            } else {
                layout(panel, anchor, false);
            }
        }
    }
}

pub fn refresh() {
    if visible() {
        unsafe {
            EnableWindow(
                GetDlgItem(PANEL.get(), PREVIOUS as i32),
                SESSION.with_borrow(|s| s.previous.is_some()) as i32,
            );
            InvalidateRect(PANEL.get(), null_mut(), 0);
        }
    }
}

fn visible() -> bool {
    let panel = PANEL.get();
    !panel.is_null() && unsafe { IsWindowVisible(panel) } != 0
}

pub fn confirm_reset(owner: HWND) {
    CONFIRMING.set(true);
    let accepted = unsafe {
        MessageBoxW(
            owner,
            w!("Start a new session and archive the current statistics?"),
            w!("Reset NetSpeed session"),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST,
        ) == IDYES
    };
    CONFIRMING.set(false);
    if accepted {
        SESSION.with_borrow_mut(|session| session.reset());
        MONITOR.with_borrow_mut(|monitor| {
            monitor.reset_baseline();
            monitor.history.clear();
        });
        show_history(false);
        refresh();
    }
}

fn show_history(previous: bool) {
    HISTORY.set(previous);
    let panel = PANEL.get();
    if !panel.is_null() {
        unsafe {
            SetWindowTextW(
                GetDlgItem(panel, PREVIOUS as i32),
                if previous {
                    w!("Current session")
                } else {
                    w!("Previous session")
                },
            );
        }
    }
}

unsafe fn layout(panel: HWND, anchor: HWND, reveal: bool) {
    unsafe {
        let monitor = MonitorFromWindow(anchor, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let work = info.rcWork;
        let dpi = if anchor.is_null() {
            GetDpiForWindow(FindWindowW(w!("Shell_TrayWnd"), null_mut()))
        } else {
            GetDpiForWindow(anchor)
        }
        .max(96);
        let scale = |value| value * dpi as i32 / 96;
        let width = scale(WIDTH).min(work.right - work.left);
        let height = scale(HEIGHT).min(work.bottom - work.top);
        if width <= 0 || height <= 0 {
            return;
        }
        let rect = taskbar::rect(anchor).unwrap_or(RECT {
            left: work.right - scale(12),
            right: work.right - scale(12),
            top: work.bottom,
            bottom: work.bottom,
        });
        let x = (rect.right - width).clamp(work.left, work.right - width);
        let above = rect.top - scale(8) - height;
        let y = if above >= work.top {
            above
        } else {
            rect.bottom + scale(8)
        };
        let y = y.clamp(work.top, work.bottom - height);
        let resized = taskbar::rect(panel)
            .is_none_or(|old| old.right - old.left != width || old.bottom - old.top != height);
        SetWindowPos(
            panel,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | if reveal { SWP_SHOWWINDOW } else { SWP_NOZORDER },
        );
        if resized {
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, scale(14), scale(14));
            if SetWindowRgn(panel, region, 1) == 0 {
                DeleteObject(region);
            }
        }
        for (id, button_x, button_w) in [(PREVIOUS, 16, 139), (RESET, 205, 119)] {
            MoveWindow(
                GetDlgItem(panel, id as i32),
                width * button_x / WIDTH,
                height - scale(44),
                width * button_w / WIDTH,
                scale(28),
                1,
            );
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CREATE => {
                for (id, label) in [
                    (RESET, w!("Reset session")),
                    (PREVIOUS, w!("Previous session")),
                ] {
                    let button = CreateWindowExW(
                        0,
                        w!("BUTTON"),
                        label,
                        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                        0,
                        0,
                        0,
                        0,
                        hwnd,
                        id as HMENU,
                        GetModuleHandleW(null_mut()),
                        null_mut(),
                    );
                    SendMessageW(
                        button,
                        WM_SETFONT,
                        GetStockObject(DEFAULT_GUI_FONT) as WPARAM,
                        1,
                    );
                }
            }
            WM_PAINT => paint(hwnd),
            WM_ACTIVATE if wp & 0xffff == WA_INACTIVE as usize && !CONFIRMING.get() => {
                ShowWindow(hwnd, SW_HIDE);
            }
            WM_KEYDOWN if wp == 27 => {
                ShowWindow(hwnd, SW_HIDE);
            }
            WM_CLOSE => {
                ShowWindow(hwnd, SW_HIDE);
            }
            WM_COMMAND => match wp & 0xffff {
                RESET => confirm_reset(hwnd),
                PREVIOUS => {
                    show_history(!HISTORY.get());
                    refresh();
                }
                _ => {}
            },
            WM_NCDESTROY => {
                PANEL.set(null_mut());
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}

unsafe fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        if !dc.is_null() && GetClientRect(hwnd, &mut rect) != 0 {
            let background = CreateSolidBrush(COLOR_BG);
            FillRect(dc, &rect, background);
            DeleteObject(background);
            SetBkMode(dc, TRANSPARENT as i32);
            let scale = |v| v * rect.bottom / HEIGHT;
            let font = font(scale(13), FW_NORMAL as i32);
            let heading = self::font(scale(13), FW_SEMIBOLD as i32);
            let previous = SelectObject(dc, font);
            let left = rect.right * 16 / WIDTH;
            let right = rect.right - left;
            let line = |y, label: &str, value: &str, color: COLORREF| {
                text(
                    dc,
                    (left, scale(y), right, scale(y + 18)),
                    label,
                    color,
                    DT_LEFT,
                );
                text(
                    dc,
                    (rect.right * 120 / WIDTH, scale(y), right, scale(y + 18)),
                    value,
                    COLOR_TEXT,
                    DT_RIGHT,
                );
            };
            MONITOR.with_borrow(|monitor| {
                SESSION.with_borrow(|session| {
                    let previous = HISTORY.get() && session.previous.is_some();
                    let record = if previous {
                        session.previous.as_ref().unwrap()
                    } else {
                        &session.record
                    };
                    SelectObject(dc, heading);
                    line(
                        15,
                        if previous {
                            "Previous session"
                        } else {
                            "Network activity"
                        },
                        "",
                        COLOR_TEXT,
                    );
                    SelectObject(dc, font);
                    let state = if previous {
                        "Archived"
                    } else if monitor.paused {
                        "Paused"
                    } else if monitor.connected {
                        "Connected"
                    } else {
                        "Disconnected"
                    };
                    let adapter = if previous {
                        record.adapter.as_deref()
                    } else {
                        monitor.active.as_deref()
                    };
                    line(39, state, adapter.unwrap_or("No adapter"), COLOR_MUTED);
                    let current = |rate| {
                        if previous || !monitor.connected || monitor.paused {
                            "—".into()
                        } else {
                            speed(rate)
                        }
                    };
                    line(63, "↓ Download", &current(monitor.rates.down), COLOR_GREEN);
                    line(83, "↑ Upload", &current(monitor.rates.up), COLOR_BLUE);
                    let current_ping = (!previous).then_some(monitor.latency).flatten();
                    line(
                        103,
                        "Ping",
                        &current_ping.map_or("Unavailable".into(), |ms| format!("{ms} ms")),
                        COLOR_GREEN,
                    );

                    for (y, title) in [
                        (134, "Session data usage"),
                        (230, "Peak speed"),
                        (304, "Session details"),
                    ] {
                        let separator = CreateSolidBrush(0x00483e36);
                        let border = RECT {
                            left,
                            top: scale(y - 7),
                            right,
                            bottom: scale(y - 7) + 1,
                        };
                        FillRect(dc, &border, separator);
                        DeleteObject(separator);
                        SelectObject(dc, heading);
                        line(y, title, "", COLOR_TEXT);
                        SelectObject(dc, font);
                    }
                    line(156, "Downloaded", &session::bytes(record.down), COLOR_MUTED);
                    line(176, "Uploaded", &session::bytes(record.up), COLOR_MUTED);
                    line(
                        196,
                        "Total usage",
                        &session::bytes(record.down.saturating_add(record.up)),
                        COLOR_TEXT,
                    );
                    let peak = |p: &Peak| {
                        p.at.map_or("—".into(), |at| {
                            format!("{}   {}", speed(p.speed), session::time(at, "%H:%M:%S"))
                        })
                    };
                    line(252, "Peak download", &peak(&record.peak_down), COLOR_GREEN);
                    line(272, "Peak upload", &peak(&record.peak_up), COLOR_BLUE);
                    line(
                        326,
                        "Started",
                        &session::time(record.started, "%d %b %Y  %H:%M:%S"),
                        COLOR_MUTED,
                    );
                    let duration = record.duration;
                    line(
                        346,
                        "Duration",
                        &format!(
                            "{:02}:{:02}:{:02}",
                            duration / 3600,
                            duration / 60 % 60,
                            duration % 60
                        ),
                        COLOR_MUTED,
                    );
                    let ping = &record.ping;
                    line(
                        366,
                        "Ping min / avg / max",
                        &ping.average().map_or("Unavailable".into(), |avg| {
                            format!("{} / {avg:.1} / {} ms", ping.min, ping.max)
                        }),
                        COLOR_MUTED,
                    );
                    if session.storage_error {
                        line(386, "Unable to save statistics", "", COLOR_MUTED);
                    }
                })
            });
            SelectObject(dc, previous);
            DeleteObject(font);
            DeleteObject(heading);
        }
        EndPaint(hwnd, &ps);
    }
}

unsafe fn font(size: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            w!("Segoe UI"),
        )
    }
}

unsafe fn text(
    dc: HDC,
    (left, top, right, bottom): (i32, i32, i32, i32),
    value: &str,
    color: COLORREF,
    flags: u32,
) {
    let mut bounds = RECT {
        left,
        top,
        right,
        bottom,
    };
    let encoded: Vec<_> = value.encode_utf16().collect();
    unsafe {
        SetTextColor(dc, color);
        DrawTextW(
            dc,
            encoded.as_ptr(),
            encoded.len() as i32,
            &mut bounds,
            flags | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }
}
