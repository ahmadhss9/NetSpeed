use crate::{
    config::{CONFIG, color},
    network::MONITOR,
};
use windows_sys::{
    Win32::{
        Foundation::{COLORREF, HWND, RECT},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::GetClientRect,
    },
    w,
};

pub const KEY: COLORREF = rgb(255, 0, 255);
const SURFACE: COLORREF = rgb(22, 25, 31);
const BORDER: COLORREF = rgb(58, 64, 74);
const TEXT: COLORREF = rgb(236, 241, 246);
const MUTED: COLORREF = rgb(167, 177, 192);

const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    r | (g << 8) | (b << 16)
}

pub fn paint(hwnd: HWND) {
    unsafe {
        let mut paint = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut paint);
        let mut bounds = RECT::default();
        if !dc.is_null()
            && GetClientRect(hwnd, &mut bounds) != 0
            && bounds.right > 0
            && bounds.bottom > 0
        {
            let mem = CreateCompatibleDC(dc);
            let bitmap = CreateCompatibleBitmap(dc, bounds.right, bounds.bottom);
            if !mem.is_null() && !bitmap.is_null() {
                let previous = SelectObject(mem, bitmap);
                CONFIG.with_borrow(|config| draw(mem, bounds, config));
                BitBlt(dc, 0, 0, bounds.right, bounds.bottom, mem, 0, 0, SRCCOPY);
                SelectObject(mem, previous);
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            if !mem.is_null() {
                DeleteDC(mem);
            }
        }
        EndPaint(hwnd, &paint);
    }
}

fn draw(dc: HDC, bounds: RECT, config: &crate::config::Config) {
    let x = |value| (bounds.right * value + 108) / 216;
    let y = |value| (bounds.bottom * value + 16) / 32;
    let safe_color = |value| {
        let color = color(value);
        if color == KEY { KEY - 1 } else { color }
    };
    let down = safe_color(config.down_color);
    let up = safe_color(config.up_color);
    let (surface, border, text, muted) = if config.light() {
        (
            rgb(247, 249, 252),
            rgb(167, 175, 185),
            rgb(22, 27, 34),
            rgb(77, 86, 100),
        )
    } else {
        (SURFACE, BORDER, TEXT, MUTED)
    };
    unsafe {
        let key = CreateSolidBrush(KEY);
        FillRect(dc, &bounds, key);
        DeleteObject(key);
        let fill = CreateSolidBrush(surface);
        let border = CreatePen(PS_SOLID, 1, border);
        let prior_brush = SelectObject(dc, fill);
        let prior_pen = SelectObject(dc, border);
        RoundRect(dc, 0, 0, bounds.right, bounds.bottom, x(8), y(8));

        SetBkMode(dc, TRANSPARENT as i32);
        let font = CreateFontW(
            -y(i32::from(config.text_size)),
            0,
            0,
            0,
            FW_SEMIBOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            DEFAULT_PITCH as u32,
            w!("Segoe UI"),
        );
        let prior_font = SelectObject(dc, font);
        MONITOR.with_borrow(|monitor| {
            let reading = |rate| {
                if monitor.connected && !monitor.paused {
                    config.present_speed(rate)
                } else {
                    "—".into()
                }
            };
            if config.down {
                label(dc, x(7), y(2), "↓", down);
                label(dc, x(22), y(2), &reading(monitor.rates.down), text);
            }
            if config.up {
                label(dc, x(7), y(16), "↑", up);
                label(dc, x(22), y(16), &reading(monitor.rates.up), text);
            }
            if config.ping {
                label(dc, x(177), y(2), "PING", muted);
                let ping = monitor.latency.map_or("—".into(), |ms| format!("{ms} ms"));
                label(dc, x(177), y(16), &ping, down);
            }
            if !config.graph {
                return;
            }
            let maximum = monitor
                .history
                .iter()
                .map(|r| r.down.max(r.up))
                .fold(1000.0, f64::max);
            for (downloading, color) in [(true, down), (false, up)] {
                if (downloading && !config.down) || (!downloading && !config.up) {
                    continue;
                }
                let pen = CreatePen(PS_SOLID, 1, color);
                SelectObject(dc, pen);
                let mut points = [windows_sys::Win32::Foundation::POINT::default(); 56];
                let len = monitor.history.len();
                for (i, sample) in monitor.history.iter().enumerate() {
                    let rate = if downloading { sample.down } else { sample.up };
                    let inset = if downloading { 2 } else { 0 };
                    points[i].x = x(165 - (len - 1 - i) as i32 * 67 / 55);
                    points[i].y = y(26 - inset) - (f64::from(y(19)) * rate / maximum) as i32;
                }
                Polyline(dc, points.as_ptr(), len as i32);
                SelectObject(dc, border);
                DeleteObject(pen);
            }
        });

        SelectObject(dc, prior_font);
        SelectObject(dc, prior_pen);
        SelectObject(dc, prior_brush);
        DeleteObject(font);
        DeleteObject(border);
        DeleteObject(fill);
    }
}

unsafe fn label(dc: HDC, x: i32, y: i32, text: &str, color: COLORREF) {
    let text: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        SetTextColor(dc, color);
        TextOutW(dc, x, y, text.as_ptr(), text.len() as i32);
    }
}
