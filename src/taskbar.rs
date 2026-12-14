use crate::network::{MONITOR, PING_READY};
use crate::{panel, session::SESSION};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFOEXW, MonitorFromWindow,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetProcessDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::*,
        },
    },
    w,
};

const REFRESH: usize = 1;
const SAMPLE: usize = 2;
const WIDGET_WIDTH: i32 = 216;
const WIDGET_HEIGHT: i32 = 32;

#[derive(Clone, Copy)]
struct Area {
    bar: HWND,
    screen: RECT,
    first: i32,
    last: i32,
    top: i32,
    width: i32,
    height: i32,
    device: [u16; 32],
}

#[derive(Clone, Copy)]
struct Drag {
    start: POINT,
    grab: i32,
    moved: bool,
}

thread_local! {
    static WIDGET: Cell<HWND> = const { Cell::new(null_mut()) };
    static CONTROLLER: Cell<HWND> = const { Cell::new(null_mut()) };
    static POSITION: Cell<Option<([u16; 32], u16)>> = const { Cell::new(None) };
    static DRAG: Cell<Option<Drag>> = const { Cell::new(None) };
}

pub fn run() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if !panel::register() {
            return;
        }
        let instance = GetModuleHandleW(null_mut());
        let classes: [(*const u16, WNDPROC); 2] = [
            (w!("NetSpeed.Controller"), Some(controller)),
            (w!("NetSpeed.Widget"), Some(widget_proc)),
        ];
        for (name, proc) in classes {
            let class = WNDCLASSW {
                hInstance: instance,
                lpfnWndProc: proc,
                lpszClassName: name,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return;
            }
        }

        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("NetSpeed.Controller"),
            w!("NetSpeed"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if window.is_null() {
            return;
        }

        let mut message = MSG::default();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn controller(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CREATE => {
                CONTROLLER.set(hwnd);
                POSITION.set(read_position());
                sync_widget(None);
                sample(hwnd);
                SESSION.with_borrow_mut(|session| session.save());
                if SetTimer(hwnd, REFRESH, 750, None) == 0
                    || SetTimer(hwnd, SAMPLE, 1000, None) == 0
                {
                    return -1;
                }
            }
            WM_TIMER if wp == SAMPLE => {
                sample(hwnd);
            }
            PING_READY => {
                if let Some(ping) = MONITOR.with_borrow_mut(|monitor| monitor.receive_ping()) {
                    SESSION.with_borrow_mut(|session| session.ping(ping));
                }
                repaint_widget();
                panel::refresh();
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_TIMER => {
                if DRAG.get().is_none() {
                    sync_widget(None);
                }
            }
            WM_DESTROY => {
                SESSION.with_borrow_mut(|session| session.save());
                WIDGET.with(|window| DestroyWindow(window.replace(null_mut())));
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}

fn sample(hwnd: HWND) {
    MONITOR.with_borrow_mut(|monitor| {
        let delta = monitor.sample(hwnd);
        SESSION.with_borrow_mut(|session| {
            session.traffic(delta, monitor.rates, monitor.active.as_deref());
        });
    });
    repaint_widget();
    panel::refresh();
}

fn repaint_widget() {
    let widget = WIDGET.get();
    if !widget.is_null() && unsafe { IsWindowVisible(widget) } != 0 {
        unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(widget, null_mut(), 0) };
    }
}

unsafe extern "system" fn widget_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => crate::widget::paint(hwnd),
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_LBUTTONDOWN => {
                if let (Some(cursor), Some(bounds)) = (cursor(), rect(hwnd)) {
                    DRAG.set(Some(Drag {
                        start: cursor,
                        grab: cursor.x - bounds.left,
                        moved: false,
                    }));
                    SetCapture(hwnd);
                }
            }
            WM_MOUSEMOVE => {
                if let (Some(mut drag), Some(cursor)) = (DRAG.get(), cursor()) {
                    drag.moved |= (cursor.x - drag.start.x).abs() >= GetSystemMetrics(SM_CXDRAG)
                        || (cursor.y - drag.start.y).abs() >= GetSystemMetrics(SM_CYDRAG);
                    DRAG.set(Some(drag));
                    if drag.moved
                        && let Some(area) = areas()
                            .into_iter()
                            .find(|area| area.bar == GetWindow(hwnd, GW_OWNER))
                    {
                        place(hwnd, area, cursor.x - drag.grab);
                    }
                }
            }
            WM_LBUTTONUP => {
                let drag = DRAG.replace(None);
                ReleaseCapture();
                if drag.is_some_and(|drag| !drag.moved) {
                    panel::toggle(CONTROLLER.get(), hwnd);
                }
                if let (Some(drag), Some(cursor)) = (drag, cursor())
                    && drag.moved
                {
                    let available = areas();
                    let target = available
                        .iter()
                        .find(|area| contains(area.screen, cursor))
                        .or_else(|| {
                            available
                                .iter()
                                .find(|area| area.bar == GetWindow(hwnd, GW_OWNER))
                        });
                    if let Some(area) = target {
                        let range = i64::from(area.last - area.first);
                        let x = (cursor.x - drag.grab).clamp(area.first, area.last);
                        let fraction = if range == 0 {
                            0
                        } else {
                            (i64::from(x - area.first) * i64::from(u16::MAX) / range) as u16
                        };
                        let position = (area.device, fraction);
                        POSITION.set(Some(position));
                        save_position(position);
                        sync_widget(Some(*area));
                    }
                }
            }
            WM_CAPTURECHANGED => DRAG.set(None),
            WM_NCDESTROY => {
                if WIDGET.get() == hwnd {
                    WIDGET.set(null_mut());
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}

fn sync_widget(preferred: Option<Area>) {
    let area = preferred.or_else(|| {
        let available = areas();
        POSITION
            .get()
            .and_then(|(device, _)| available.iter().find(|area| area.device == device).copied())
            .or_else(|| available.first().copied())
    });

    unsafe {
        let mut hwnd = WIDGET.get();
        let Some(area) = area else {
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_HIDE);
            }
            panel::follow(null_mut());
            return;
        };
        if hwnd.is_null() || IsWindow(hwnd) == 0 || GetWindow(hwnd, GW_OWNER) != area.bar {
            if !hwnd.is_null() {
                DestroyWindow(hwnd);
            }
            hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("NetSpeed.Widget"),
                w!("NetSpeed"),
                WS_POPUP,
                0,
                0,
                area.width,
                area.height,
                area.bar,
                null_mut(),
                GetModuleHandleW(null_mut()),
                null_mut(),
            );
            if hwnd.is_null() {
                return;
            }
            WIDGET.set(hwnd);
            if SetLayeredWindowAttributes(hwnd, crate::widget::KEY, 237, LWA_COLORKEY | LWA_ALPHA)
                == 0
            {
                DestroyWindow(hwnd);
                return;
            }
        }
        let fraction = POSITION
            .get()
            .filter(|(device, _)| *device == area.device)
            .map_or(u16::MAX, |(_, fraction)| fraction);
        let x = area.first
            + (i64::from(area.last - area.first) * i64::from(fraction) / i64::from(u16::MAX))
                as i32;
        place(hwnd, area, x);
    }
}

fn place(hwnd: HWND, area: Area, x: i32) {
    let at = POINT {
        x: x.clamp(area.first, area.last),
        y: area.top,
    };
    unsafe {
        if IsWindowVisible(hwnd) != 0
            && rect(hwnd).is_some_and(|r| {
                r.left == at.x
                    && r.top == at.y
                    && r.right - r.left == area.width
                    && r.bottom - r.top == area.height
            })
        {
            return;
        }
        SetWindowPos(
            hwnd,
            HWND_TOP,
            at.x,
            at.y,
            area.width,
            area.height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        panel::follow(hwnd);
    }
}

fn areas() -> Vec<Area> {
    let mut result = Vec::new();
    unsafe {
        let primary = FindWindowW(w!("Shell_TrayWnd"), null_mut());
        result.extend(area(primary));
        let mut secondary = null_mut();
        loop {
            secondary = FindWindowExW(
                null_mut(),
                secondary,
                w!("Shell_SecondaryTrayWnd"),
                null_mut(),
            );
            if secondary.is_null() {
                break;
            }
            result.extend(area(secondary));
        }
    }
    result
}

fn area(bar: HWND) -> Option<Area> {
    let screen = rect(bar)?;
    let bar_width = screen.right - screen.left;
    let bar_height = screen.bottom - screen.top;
    unsafe {
        if IsWindowVisible(bar) == 0 || bar_width <= bar_height {
            return None;
        }
        let monitor = MonitorFromWindow(bar, MONITOR_DEFAULTTONULL);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of_val(&info) as u32;
        if GetMonitorInfoW(monitor, &mut info.monitorInfo) == 0 {
            return None;
        }
        let screen_y = screen.top.max(info.monitorInfo.rcMonitor.top);
        let visible = screen.bottom.min(info.monitorInfo.rcMonitor.bottom) - screen_y;
        let dpi = GetDpiForWindow(bar).max(96) as i32;
        let scale = |value| (value * dpi + 48) / 96;
        let width = scale(WIDGET_WIDTH);
        let height = scale(WIDGET_HEIGHT).min(bar_height - scale(4));
        if height < scale(24) || visible < height {
            return None;
        }
        let tray = [
            w!("TrayNotifyWnd"),
            w!("ClockButton"),
            w!("TrayClockWClass"),
        ]
        .into_iter()
        .filter_map(|class| rect(FindWindowExW(bar, null_mut(), class, null_mut())))
        .filter(|r| r.left > screen.left && r.left < screen.right && r.right > r.left)
        .map(|r| r.left)
        .min()?;
        let first = screen.left.max(info.monitorInfo.rcMonitor.left) + scale(6);
        let last = tray.min(info.monitorInfo.rcMonitor.right) - scale(6) - width;
        (last >= first).then_some(Area {
            bar,
            screen,
            first,
            last,
            width,
            height,
            device: info.szDevice,
            top: (screen.top + (bar_height - height) / 2)
                .clamp(screen_y, screen_y + visible - height),
        })
    }
}

fn contains(r: RECT, p: POINT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

pub fn rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    (!hwnd.is_null() && unsafe { GetWindowRect(hwnd, &mut r) } != 0).then_some(r)
}

fn cursor() -> Option<POINT> {
    let mut at = POINT::default();
    (unsafe { GetCursorPos(&mut at) } != 0).then_some(at)
}

fn position_path() -> Option<std::path::PathBuf> {
    Some(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("NetSpeed")
            .join("position"),
    )
}

fn read_position() -> Option<([u16; 32], u16)> {
    let text = std::fs::read_to_string(position_path()?).ok()?;
    let (name, fraction) = text.trim_end().split_once('\n')?;
    let mut device = [0; 32];
    let name: Vec<_> = name.encode_utf16().collect();
    device.get_mut(..name.len())?.copy_from_slice(&name);
    Some((device, fraction.parse().ok()?))
}

fn save_position((device, fraction): ([u16; 32], u16)) {
    let Some(path) = position_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
        let name = String::from_utf16_lossy(&device);
        let temporary = path.with_extension("tmp");
        if std::fs::write(
            &temporary,
            format!("{}\n{fraction}", name.trim_end_matches('\0')),
        )
        .is_ok()
        {
            let _ = std::fs::rename(temporary, path);
        }
    }
}
