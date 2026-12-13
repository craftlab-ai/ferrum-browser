use crate::ui::theme::ThemeMode;
use winit::window::{Icon, Window};

#[cfg(target_os = "windows")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::HWND;
#[cfg(target_os = "windows")]
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DwmSetWindowAttribute,
};
#[cfg(target_os = "windows")]
use windows::Win32::System::SystemInformation::GetLocalTime;
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_CLIPCHILDREN,
};

/// Applies Windows 11 DWM caption/border colors matching Dark (`#0B0C0E`) or Light (`#FAFAFA`)
/// mode and ensures `WS_CLIPCHILDREN` is enabled for flicker-free WebView2 hosting.
#[cfg(target_os = "windows")]
pub fn apply_windows_chrome(window: &Window, mode: ThemeMode) {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(win32) = handle.as_raw()
    {
        let hwnd = HWND(win32.hwnd.get() as *mut std::ffi::c_void);
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style | (WS_CLIPCHILDREN.0 as isize));

            // Windows 11 DWM COLORREF layout is 0x00BBGGRR
            let (dark_mode, caption_bg, caption_text, border_color): (u32, u32, u32, u32) =
                match mode {
                    ThemeMode::Dark => (1, 0x000E_0C0B, 0x00F3_F1F0, 0x002D_2724),
                    ThemeMode::Light => (0, 0x00FA_FAFA, 0x0014_1211, 0x00E4_DEDC),
                };

            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark_mode).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                (&raw const caption_bg).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TEXT_COLOR,
                (&raw const caption_text).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&raw const border_color).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_windows_chrome(_window: &Window, _mode: ThemeMode) {}

/// Opens Windows Default Apps settings so the user can assign Ferrum as default browser.
pub fn open_windows_default_apps() {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "ms-settings:defaultapps"])
            .spawn();
    }
}

/// Returns local `(HH:MM, "SÁB · 12 DEZ")` directly from Win32 `GetLocalTime` with zero extra crates.
#[cfg(target_os = "windows")]
pub fn local_clock_strings() -> (String, String) {
    let st = unsafe { GetLocalTime() };
    let time_str = format!("{:02}:{:02}", st.wHour, st.wMinute);
    let dow = match st.wDayOfWeek {
        0 => "DOM",
        1 => "SEG",
        2 => "TER",
        3 => "QUA",
        4 => "QUI",
        5 => "SEX",
        6 => "SÁB",
        _ => "---",
    };
    let mon = match st.wMonth {
        1 => "JAN",
        2 => "FEV",
        3 => "MAR",
        4 => "ABR",
        5 => "MAI",
        6 => "JUN",
        7 => "JUL",
        8 => "AGO",
        9 => "SET",
        10 => "OUT",
        11 => "NOV",
        12 => "DEZ",
        _ => "---",
    };
    let date_str = format!("{dow} · {:02} {mon}", st.wDay);
    (time_str, date_str)
}

#[cfg(not(target_os = "windows"))]
pub fn local_clock_strings() -> (String, String) {
    ("00:00".to_string(), "FERRUM".to_string())
}

/// Generates a 64x64 supersampled monochrome RGBA window icon matching the Stealth CL monogram.
pub fn build_craftlab_window_icon() -> Option<Icon> {
    const SIZE: usize = 64;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut r_acc = 0u32;
            let mut g_acc = 0u32;
            let mut b_acc = 0u32;
            let mut a_acc = 0u32;

            for sy in 0..2 {
                for sx in 0..2 {
                    let u = ((x as f32 + (sx as f32 + 0.5) * 0.5) / SIZE as f32) * 512.0;
                    let v = ((y as f32 + (sy as f32 + 0.5) * 0.5) / SIZE as f32) * 512.0;
                    let (r, g, b, a) = sample_stealth_mark(u, v);
                    r_acc += r as u32;
                    g_acc += g as u32;
                    b_acc += b as u32;
                    a_acc += a as u32;
                }
            }

            let idx = (y * SIZE + x) * 4;
            rgba[idx] = (r_acc / 4) as u8;
            rgba[idx + 1] = (g_acc / 4) as u8;
            rgba[idx + 2] = (b_acc / 4) as u8;
            rgba[idx + 3] = (a_acc / 4) as u8;
        }
    }

    Icon::from_rgba(rgba, SIZE as u32, SIZE as u32).ok()
}

fn sample_stealth_mark(x: f32, y: f32) -> (u8, u8, u8, u8) {
    if !inside_rounded_rect(x, y, 0.0, 0.0, 512.0, 512.0, 108.0) {
        return (0, 0, 0, 0);
    }

    // Brushed steel monochrome accent block: M320 208 H394 V258 H320 Z
    if (320.0..=394.0).contains(&x) && (208.0..=258.0).contains(&y) {
        return (138, 144, 155, 255); // #8A909B
    }

    // Inner L: M226 208 H274 V276 H394 V324 H226 Z
    let in_l = ((226.0..=274.0).contains(&x) && (208.0..=324.0).contains(&y))
        || ((226.0..=394.0).contains(&x) && (276.0..=324.0).contains(&y));
    if in_l {
        return (240, 241, 243, 255); // #F0F1F3
    }

    // Outer chamfered C
    let in_outer_box = (118.0..=394.0).contains(&x)
        && (116.0..=396.0).contains(&y)
        && (x + y >= 284.0)
        && (x - y >= -228.0);
    let in_inner_cutout = (170.0..=395.0).contains(&x)
        && (168.0..=344.0).contains(&y)
        && (x + y >= 358.0)
        && (x - y >= -154.0);

    if in_outer_box && !in_inner_cutout {
        return (240, 241, 243, 255);
    }

    if !inside_rounded_rect(x, y, 12.0, 12.0, 488.0, 488.0, 96.0) {
        return (36, 39, 45, 255); // #24272D
    }

    (11, 12, 14, 255) // #0B0C0E
}

fn inside_rounded_rect(x: f32, y: f32, rx: f32, ry: f32, rw: f32, rh: f32, radius: f32) -> bool {
    let cx = x.clamp(rx + radius, rx + rw - radius);
    let cy = y.clamp(ry + radius, ry + rh - radius);
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius
}
