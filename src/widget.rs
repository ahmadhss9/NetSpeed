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
const DOWN: COLORREF = rgb(73, 227, 144);
const UP: COLORREF = rgb(88, 169, 255);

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
                draw(mem, bounds);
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

unsafe fn draw(dc: HDC, bounds: RECT) {
    let x = |value| (bounds.right * value + 108) / 216;
    let y = |value| (bounds.bottom * value + 16) / 32;
    unsafe {
        let key = CreateSolidBrush(KEY);
        FillRect(dc, &bounds, key);
        DeleteObject(key);
        let fill = CreateSolidBrush(SURFACE);
        let border = CreatePen(PS_SOLID, 1, BORDER);
        let prior_brush = SelectObject(dc, fill);
        let prior_pen = SelectObject(dc, border);
        RoundRect(dc, 0, 0, bounds.right, bounds.bottom, x(8), y(8));

        SetBkMode(dc, TRANSPARENT as i32);
        let font = CreateFontW(
            -y(11),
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
        label(dc, x(7), y(2), "↓", DOWN);
        label(dc, x(7), y(16), "↑", UP);
        label(dc, x(22), y(2), "— KB/s", TEXT);
        label(dc, x(22), y(16), "— KB/s", TEXT);
        label(dc, x(177), y(2), "PING", MUTED);
        label(dc, x(177), y(16), "— ms", DOWN);
        for (color, level) in [(DOWN, y(23)), (UP, y(25))] {
            let pen = CreatePen(PS_SOLID, 1, color);
            SelectObject(dc, pen);
            MoveToEx(dc, x(98), level, std::ptr::null_mut());
            LineTo(dc, x(165), level);
            SelectObject(dc, border);
            DeleteObject(pen);
        }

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
