//! Platform specifics: lock on Win+L and screen capture (Windows only), and the system language.

#[cfg(windows)]
mod imp {
    use std::sync::OnceLock;

    use pwman_core::tr;
    use tauri::{AppHandle, Manager};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows::Win32::System::RemoteDesktop::WTSRegisterSessionNotification;
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };

    const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
    const WTS_SESSION_LOCK: usize = 0x7;
    const NOTIFY_FOR_THIS_SESSION: u32 = 0;
    const SUBCLASS_ID: usize = 0x5057_4D4E; // "PWMN"

    static APP: OnceLock<AppHandle> = OnceLock::new();

    /// The Windows display language, as a locale ("pt-BR" for any Portuguese, else "en").
    pub fn system_locale() -> String {
        const LANG_PORTUGUESE: u16 = 0x16;
        let id = unsafe { GetUserDefaultUILanguage() };
        if id & 0x3ff == LANG_PORTUGUESE { "pt-BR".into() } else { "en".into() }
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if msg == WM_WTSSESSION_CHANGE
            && wparam.0 == WTS_SESSION_LOCK
            && let Some(app) = APP.get()
        {
            crate::state::on_system_lock(app);
        }
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    /// Ask Windows to tell the main window when the session is locked (Win+L).
    /// Must run on the main (UI) thread.
    pub fn watch_session_lock(app: &AppHandle) {
        let Some(window) = app.get_webview_window("main") else { return };
        let Ok(hwnd) = window.hwnd() else { return };
        let _ = APP.set(app.clone());
        unsafe {
            if SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0).as_bool() {
                let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            }
        }
    }

    /// Capture all monitors as one BGRA image.
    pub fn capture_screen() -> Result<(usize, usize, Vec<u8>), String> {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if w <= 0 || h <= 0 {
                return Err(tr!("Couldn't find a screen to capture."));
            }
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let bitmap = CreateCompatibleBitmap(screen_dc, w, h);
            let old = SelectObject(mem_dc, bitmap.into());
            let copied = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), x, y, SRCCOPY | CAPTUREBLT);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down rows
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels = vec![0u8; w as usize * h as usize * 4];
            let lines =
                GetDIBits(mem_dc, bitmap, 0, h as u32, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            SelectObject(mem_dc, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
            if copied.is_err() || lines == 0 {
                return Err(tr!("Couldn't capture the screen."));
            }
            // GDI leaves alpha at 0: make the image opaque.
            for px in pixels.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
            Ok((w as usize, h as usize, pixels))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use pwman_core::tr;
    use tauri::AppHandle;

    pub fn watch_session_lock(_app: &AppHandle) {}

    pub fn capture_screen() -> Result<(usize, usize, Vec<u8>), String> {
        Err(tr!("Scanning the screen is only supported on Windows. Save the QR code as an image instead."))
    }

    /// The locale from the environment (`LC_ALL`, `LC_MESSAGES`, `LANG`), e.g. `pt_BR.UTF-8`.
    pub fn system_locale() -> String {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find(|v| !v.is_empty())
            .unwrap_or_default()
    }
}

pub use imp::{capture_screen, system_locale, watch_session_lock};
