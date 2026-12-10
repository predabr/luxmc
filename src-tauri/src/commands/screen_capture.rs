use crate::error::AppResult;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSource {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub width: i32,
    pub height: i32,
    pub thumbnail: String,
}

#[cfg(target_os = "windows")]
mod win {
    use super::CaptureSource;
    use base64::Engine;
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        EnumDisplayMonitors, GetDC, GetDIBits, GetMonitorInfoW, ReleaseDC, SelectObject,
        SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, COLORONCOLOR,
        DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO, SRCCOPY,
    };
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowRect, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SetWindowLongPtrW,
        ShowWindow, GWL_EXSTYLE, SW_HIDE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    const BMP_HEADER_LEN: usize = 122;

    struct GdiSurface {
        dc: HDC,
        bmp: HBITMAP,
        old: HGDIOBJ,
        w: i32,
        h: i32,
    }

    unsafe impl Send for GdiSurface {}

    impl GdiSurface {
        unsafe fn new(ref_dc: HDC, w: i32, h: i32) -> Result<Self, String> {
            let dc = CreateCompatibleDC(Some(ref_dc));
            if dc.is_invalid() {
                return Err("Falha ao criar DC de captura".into());
            }
            let bmp = CreateCompatibleBitmap(ref_dc, w, h);
            if bmp.is_invalid() {
                let _ = DeleteDC(dc);
                return Err("Falha ao criar bitmap de captura".into());
            }
            let old = SelectObject(dc, HGDIOBJ(bmp.0));
            let _ = SetStretchBltMode(dc, COLORONCOLOR);
            Ok(Self { dc, bmp, old, w, h })
        }

        unsafe fn ensure(&mut self, ref_dc: HDC, w: i32, h: i32) -> Result<(), String> {
            if self.w == w && self.h == h && !self.dc.is_invalid() && !self.bmp.is_invalid() {
                return Ok(());
            }
            self.cleanup();
            *self = Self::new(ref_dc, w, h)?;
            Ok(())
        }

        unsafe fn cleanup(&mut self) {
            if !self.dc.is_invalid() {
                if !self.old.is_invalid() {
                    let _ = SelectObject(self.dc, self.old);
                }
                if !self.bmp.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(self.bmp.0));
                }
                let _ = DeleteDC(self.dc);
            }
            self.dc = HDC::default();
            self.bmp = HBITMAP::default();
            self.old = HGDIOBJ::default();
            self.w = 0;
            self.h = 0;
        }
    }

    impl Drop for GdiSurface {
        fn drop(&mut self) {
            unsafe {
                self.cleanup();
            }
        }
    }

    struct CaptureScratch {
        out_surface: Option<GdiSurface>,
        win_surface: Option<GdiSurface>,
        bmp_buf: Vec<u8>,
    }

    impl CaptureScratch {
        fn new() -> Self {
            Self {
                out_surface: None,
                win_surface: None,
                bmp_buf: Vec::new(),
            }
        }

        unsafe fn ensure_out(&mut self, ref_dc: HDC, w: i32, h: i32) -> Result<&GdiSurface, String> {
            if let Some(surface) = &mut self.out_surface {
                surface.ensure(ref_dc, w, h)?;
            } else {
                self.out_surface = Some(GdiSurface::new(ref_dc, w, h)?);
            }
            self.out_surface.as_ref().ok_or_else(|| "Superfície indisponível".into())
        }

        unsafe fn ensure_win(&mut self, ref_dc: HDC, w: i32, h: i32) -> Result<&GdiSurface, String> {
            if let Some(surface) = &mut self.win_surface {
                surface.ensure(ref_dc, w, h)?;
            } else {
                self.win_surface = Some(GdiSurface::new(ref_dc, w, h)?);
            }
            self.win_surface.as_ref().ok_or_else(|| "Superfície de janela indisponível".into())
        }
    }

    static STREAM_SCRATCH: OnceLock<parking_lot::Mutex<CaptureScratch>> = OnceLock::new();
    static THUMB_SCRATCH: OnceLock<parking_lot::Mutex<CaptureScratch>> = OnceLock::new();

    fn stream_scratch() -> &'static parking_lot::Mutex<CaptureScratch> {
        STREAM_SCRATCH.get_or_init(|| parking_lot::Mutex::new(CaptureScratch::new()))
    }

    fn thumb_scratch() -> &'static parking_lot::Mutex<CaptureScratch> {
        THUMB_SCRATCH.get_or_init(|| parking_lot::Mutex::new(CaptureScratch::new()))
    }

    fn write_bmp_v4_header(dst: &mut [u8], w: i32, h: i32, pixel_bytes: usize) {
        dst[..BMP_HEADER_LEN].fill(0);
        let file_size = (BMP_HEADER_LEN + pixel_bytes) as u32;
        dst[0] = b'B';
        dst[1] = b'M';
        dst[2..6].copy_from_slice(&file_size.to_le_bytes());
        dst[10..14].copy_from_slice(&(BMP_HEADER_LEN as u32).to_le_bytes());
        dst[14..18].copy_from_slice(&108u32.to_le_bytes());
        dst[18..22].copy_from_slice(&w.to_le_bytes());
        dst[22..26].copy_from_slice(&(-h).to_le_bytes());
        dst[26..28].copy_from_slice(&1u16.to_le_bytes());
        dst[28..30].copy_from_slice(&32u16.to_le_bytes());
        dst[30..34].copy_from_slice(&3u32.to_le_bytes());
        dst[34..38].copy_from_slice(&(pixel_bytes as u32).to_le_bytes());
        dst[38..42].copy_from_slice(&2835i32.to_le_bytes());
        dst[42..46].copy_from_slice(&2835i32.to_le_bytes());
        dst[54..58].copy_from_slice(&0x00FF_0000u32.to_le_bytes());
        dst[58..62].copy_from_slice(&0x0000_FF00u32.to_le_bytes());
        dst[62..66].copy_from_slice(&0x0000_00FFu32.to_le_bytes());
        dst[66..70].copy_from_slice(&0x0000_0000u32.to_le_bytes());
        dst[70..74].copy_from_slice(&0x7352_4742u32.to_le_bytes());
    }

    fn scale_dims(src_w: i32, src_h: i32, max_w: u32, max_h: u32) -> (i32, i32) {
        if src_w <= 0 || src_h <= 0 {
            return (2, 2);
        }
        let ratio = (max_w as f64 / src_w as f64).min(max_h as f64 / src_h as f64).min(1.0);
        let mut w = ((src_w as f64) * ratio).round() as i32;
        let mut h = ((src_h as f64) * ratio).round() as i32;
        w = (w.max(2) / 2) * 2;
        h = (h.max(2) / 2) * 2;
        (w.max(2), h.max(2))
    }

    unsafe extern "system" fn monitor_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data.0 as *mut Vec<RECT>);
        let mut info = MONITORINFO::default();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmonitor, &mut info).as_bool() {
            list.push(info.rcMonitor);
        }
        BOOL::from(true)
    }

    fn enumerate_monitors() -> Vec<(usize, RECT)> {
        let mut rects: Vec<RECT> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(monitor_proc),
                LPARAM(&mut rects as *mut Vec<RECT> as isize),
            );
        }
        rects.into_iter().enumerate().collect()
    }

    struct WinEntry {
        hwnd: usize,
        title: String,
        rect: RECT,
        priority: u8,
    }

    unsafe extern "system" fn window_proc(hwnd: HWND, data: LPARAM) -> BOOL {
        let (self_pid, list) = &mut *(data.0 as *mut (u32, Vec<WinEntry>));
        if list.len() >= 14 {
            return BOOL::from(false);
        }
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL::from(true);
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == *self_pid {
            return BOOL::from(true);
        }
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return BOOL::from(true);
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len <= 0 {
            return BOOL::from(true);
        }
        let title = String::from_utf16_lossy(&buf[..len as usize]).trim().to_string();
        if title.is_empty()
            || title == "Program Manager"
            || title == "Windows Input Experience"
            || title == "Settings"
            || title == "Configurações"
        {
            return BOOL::from(true);
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return BOOL::from(true);
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w < 160 || h < 100 {
            return BOOL::from(true);
        }
        let lower = title.to_ascii_lowercase();
        let priority = if lower.contains("minecraft") || lower.contains("forge") || lower.contains("fabric") || lower.contains("neoforge") {
            0
        } else {
            1
        };
        list.push(WinEntry {
            hwnd: hwnd.0 as usize,
            title,
            rect,
            priority,
        });
        BOOL::from(true)
    }

    fn enumerate_windows() -> Vec<WinEntry> {
        let mut ctx = (std::process::id(), Vec::<WinEntry>::new());
        unsafe {
            let _ = EnumWindows(
                Some(window_proc),
                LPARAM(&mut ctx as *mut (u32, Vec<WinEntry>) as isize),
            );
        }
        ctx.1.sort_by_key(|entry| entry.priority);
        ctx.1.truncate(10);
        ctx.1
    }

    fn capture_into_scratch_bmp(scratch: &mut CaptureScratch, source_id: &str, max_w: u32, max_h: u32) -> Result<(i32, i32, usize), String> {
        let clamped_w = max_w.clamp(160, 2560);
        let clamped_h = max_h.clamp(90, 1440);

        let (out_w, out_h) = if let Some(rest) = source_id.strip_prefix("monitor:") {
            let idx: usize = rest.parse().map_err(|_| "Monitor inválido".to_string())?;
            let monitors = enumerate_monitors();
            let (_, rect) = monitors
                .into_iter()
                .find(|(i, _)| *i == idx)
                .ok_or_else(|| "Monitor não encontrado".to_string())?;
            let src_w = rect.right - rect.left;
            let src_h = rect.bottom - rect.top;
            if src_w <= 0 || src_h <= 0 {
                return Err("Dimensões inválidas para tela".into());
            }
            let (out_w, out_h) = scale_dims(src_w, src_h, clamped_w, clamped_h);
            unsafe {
                let screen_dc = GetDC(None);
                if screen_dc.is_invalid() {
                    return Err("Contexto de tela indisponível".into());
                }
                let blit_res = (|| -> Result<(), String> {
                    let out_dc = scratch.ensure_out(screen_dc, out_w, out_h)?.dc;
                    let ok = if out_w == src_w && out_h == src_h {
                        BitBlt(out_dc, 0, 0, out_w, out_h, Some(screen_dc), rect.left, rect.top, SRCCOPY).is_ok()
                    } else {
                        StretchBlt(
                            out_dc,
                            0,
                            0,
                            out_w,
                            out_h,
                            Some(screen_dc),
                            rect.left,
                            rect.top,
                            src_w,
                            src_h,
                            SRCCOPY,
                        )
                        .as_bool()
                    };
                    if !ok {
                        return Err("Falha ao capturar tela".into());
                    }
                    Ok(())
                })();
                let _ = ReleaseDC(None, screen_dc);
                blit_res?;
            }
            (out_w, out_h)
        } else if let Some(rest) = source_id.strip_prefix("window:") {
            let raw: usize = rest.parse().map_err(|_| "Janela inválida".to_string())?;
            let hwnd = HWND(raw as *mut c_void);
            unsafe {
                if !IsWindow(Some(hwnd)).as_bool() {
                    return Err("Janela fechada".into());
                }
                if IsIconic(hwnd).as_bool() {
                    return Err("minimized".into());
                }
                let mut rect = RECT::default();
                let has_dwm_bounds = DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    &mut rect as *mut RECT as *mut c_void,
                    std::mem::size_of::<RECT>() as u32,
                )
                .is_ok();
                if !has_dwm_bounds && GetWindowRect(hwnd, &mut rect).is_err() {
                    return Err("Janela indisponível".into());
                }
                let mut full_rect = rect;
                let _ = GetWindowRect(hwnd, &mut full_rect);
                let print_w = (full_rect.right - full_rect.left).max(rect.right - rect.left);
                let print_h = (full_rect.bottom - full_rect.top).max(rect.bottom - rect.top);
                let src_w = rect.right - rect.left;
                let src_h = rect.bottom - rect.top;
                if src_w < 32 || src_h < 32 {
                    return Err("Janela muito pequena".into());
                }
                let (out_w, out_h) = scale_dims(src_w, src_h, clamped_w, clamped_h);
                let screen_dc = GetDC(None);
                if screen_dc.is_invalid() {
                    return Err("Contexto de tela indisponível".into());
                }
                let blit_res = (|| -> Result<(), String> {
                    if out_w == print_w && out_h == print_h {
                        let out_dc = scratch.ensure_out(screen_dc, out_w, out_h)?.dc;
                        let rendered = PrintWindow(hwnd, out_dc, PRINT_WINDOW_FLAGS(2)).as_bool()
                            || BitBlt(out_dc, 0, 0, out_w, out_h, Some(screen_dc), rect.left, rect.top, SRCCOPY).is_ok();
                        if !rendered {
                            return Err("Não foi possível capturar a janela".into());
                        }
                        return Ok(());
                    }
                    let win_dc = scratch.ensure_win(screen_dc, print_w, print_h)?.dc;
                    let printed = PrintWindow(hwnd, win_dc, PRINT_WINDOW_FLAGS(2)).as_bool();
                    let (crop_x, crop_y) = if printed {
                        ((rect.left - full_rect.left).max(0), (rect.top - full_rect.top).max(0))
                    } else {
                        if BitBlt(win_dc, 0, 0, src_w, src_h, Some(screen_dc), rect.left, rect.top, SRCCOPY).is_err() {
                            return Err("Não foi possível capturar a janela".into());
                        }
                        (0, 0)
                    };
                    let out_dc = scratch.ensure_out(screen_dc, out_w, out_h)?.dc;
                    let ok = if out_w == src_w && out_h == src_h {
                        BitBlt(out_dc, 0, 0, out_w, out_h, Some(win_dc), crop_x, crop_y, SRCCOPY).is_ok()
                    } else {
                        StretchBlt(
                            out_dc,
                            0,
                            0,
                            out_w,
                            out_h,
                            Some(win_dc),
                            crop_x,
                            crop_y,
                            src_w,
                            src_h,
                            SRCCOPY,
                        )
                        .as_bool()
                    };
                    if !ok {
                        return Err("Falha ao redimensionar janela".into());
                    }
                    Ok(())
                })();
                let _ = ReleaseDC(None, screen_dc);
                blit_res?;
                (out_w, out_h)
            }
        } else {
            return Err("Fonte de captura inválida".into());
        };

        let pixel_bytes = (out_w as usize) * (out_h as usize) * 4;
        let total_len = BMP_HEADER_LEN + pixel_bytes;
        if scratch.bmp_buf.len() < total_len {
            scratch.bmp_buf.resize(total_len, 0);
        }
        write_bmp_v4_header(&mut scratch.bmp_buf[..BMP_HEADER_LEN], out_w, out_h, pixel_bytes);

        unsafe {
            let surface = scratch.out_surface.as_ref().ok_or_else(|| "Superfície vazia".to_string())?;
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = out_w;
            bmi.bmiHeader.biHeight = -out_h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;
            let lines = GetDIBits(
                surface.dc,
                surface.bmp,
                0,
                out_h as u32,
                Some(scratch.bmp_buf[BMP_HEADER_LEN..total_len].as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if lines == 0 {
                return Err("Falha ao ler pixels da captura".into());
            }
        }
        Ok((out_w, out_h, total_len))
    }

    pub fn capture_bmp_http_response_with_origin(
        source_id: &str,
        max_w: u32,
        max_h: u32,
        keep_alive: bool,
        cors_origin: &str,
    ) -> Result<Vec<u8>, String> {
        let mut guard = stream_scratch().lock();
        let (_, _, bmp_len) = capture_into_scratch_bmp(&mut guard, source_id, max_w, max_h)?;
        let conn_hdr = if keep_alive {
            "Connection: keep-alive\r\nKeep-Alive: timeout=15"
        } else {
            "Connection: close"
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: image/bmp\r\nContent-Length: {}\r\nX-Frame-Fast: 1\r\nAccess-Control-Allow-Origin: {}\r\nVary: Origin\r\nAccess-Control-Expose-Headers: X-Frame-Fast\r\nCache-Control: no-store\r\n{}\r\n\r\n",
            bmp_len, cors_origin, conn_hdr
        );
        let mut packet = Vec::with_capacity(header.len() + bmp_len);
        packet.extend_from_slice(header.as_bytes());
        packet.extend_from_slice(&guard.bmp_buf[..bmp_len]);
        Ok(packet)
    }

    fn thumb_data_url(source_id: &str) -> Result<String, String> {
        let mut guard = thumb_scratch().lock();
        let (w, h, _) = capture_into_scratch_bmp(&mut guard, source_id, 240, 135)?;
        let pixel_count = (w as usize) * (h as usize);
        let bgra = &guard.bmp_buf[BMP_HEADER_LEN..BMP_HEADER_LEN + pixel_count * 4];
        let mut rgb = vec![0u8; pixel_count * 3];
        for (px, out) in bgra.chunks_exact(4).zip(rgb.chunks_exact_mut(3)) {
            out[0] = px[2];
            out[1] = px[1];
            out[2] = px[0];
        }
        let mut jpeg = Vec::with_capacity(16384);
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 56);
        enc.encode(&rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8)
            .map_err(|e| e.to_string())?;
        Ok(format!(
            "data:image/jpeg;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(jpeg)
        ))
    }

    pub fn list_sources() -> Vec<CaptureSource> {
        let mut out = Vec::new();
        for (idx, rect) in enumerate_monitors() {
            let id = format!("monitor:{idx}");
            let thumb = thumb_data_url(&id).unwrap_or_default();
            out.push(CaptureSource {
                id,
                name: format!("Tela {}", idx + 1),
                kind: "monitor".into(),
                width: rect.right - rect.left,
                height: rect.bottom - rect.top,
                thumbnail: thumb,
            });
        }
        for entry in enumerate_windows() {
            let id = format!("window:{}", entry.hwnd);
            if let Ok(thumb) = thumb_data_url(&id) {
                out.push(CaptureSource {
                    id,
                    name: entry.title,
                    kind: "window".into(),
                    width: entry.rect.right - entry.rect.left,
                    height: entry.rect.bottom - entry.rect.top,
                    thumbnail: thumb,
                });
            }
        }
        out
    }

    fn process_is_webview2_or_self(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        if pid == std::process::id() {
            return true;
        }
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
            fn CloseHandle(handle: *mut c_void) -> i32;
            fn QueryFullProcessImageNameW(
                process: *mut c_void,
                flags: u32,
                exe_name: *mut u16,
                size: *mut u32,
            ) -> i32;
        }
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return false;
            }
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
            let _ = CloseHandle(handle);
            if ok == 0 || len == 0 {
                return false;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
            path.ends_with("msedgewebview2.exe")
        }
    }

    pub fn hide_sharing_indicator() -> u32 {
        struct State {
            hidden: u32,
        }
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let state = &mut *(lparam.0 as *mut State);
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if !process_is_webview2_or_self(pid) {
                return BOOL(1);
            }
            let mut class_buf = [0u16; 128];
            let class_len = GetClassNameW(hwnd, &mut class_buf);
            let class_name = if class_len > 0 {
                String::from_utf16_lossy(&class_buf[..class_len as usize])
            } else {
                String::new()
            };
            let mut title_buf = [0u16; 256];
            let title_len = GetWindowTextW(hwnd, &mut title_buf);
            let title = if title_len > 0 {
                String::from_utf16_lossy(&title_buf[..title_len as usize]).to_lowercase()
            } else {
                String::new()
            };
            if title == "luxmc" || title.contains("namemc") {
                return BOOL(1);
            }
            let mut rect = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rect);
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;

            let matches_title = title.contains("compartilhando")
                || title.contains("sharing")
                || title.contains("localhost")
                || title.contains("127.0.0.1")
                || title.contains("tauri.localhost")
                || title.contains("parar de compartilhar")
                || title.contains("stop sharing");
            let is_chromium_bar = class_name.starts_with("Chrome_WidgetWin_")
                && w > 80
                && w <= 1200
                && h > 16
                && h <= 160;

            if matches_title || is_chromium_bar {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let next_ex = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
                let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex);
                let _ = ShowWindow(hwnd, SW_HIDE);
                state.hidden += 1;
            }
            BOOL(1)
        }

        let mut state = State { hidden: 0 };
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut state as *mut State as isize));
        }
        state.hidden
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::CaptureSource;
    use base64::Engine;
    use std::process::Command;

    fn detect_primary_resolution() -> (i32, i32) {
        if let Ok(output) = Command::new("xrandr").arg("--current").output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                for line in text.lines() {
                    if line.contains(" connected") {
                        for token in line.split_whitespace() {
                            if let Some((dims, _)) = token.split_once('+') {
                                if let Some((w_str, h_str)) = dims.split_once('x') {
                                    if let (Ok(w), Ok(h)) = (w_str.parse::<i32>(), h_str.parse::<i32>()) {
                                        if w >= 320 && h >= 240 {
                                            return (w, h);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        (1920, 1080)
    }

    fn capture_frame_bytes(max_w: u32, max_h: u32) -> Result<(Vec<u8>, &'static str, bool), String> {
        let is_wayland = std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        let (screen_w, screen_h) = detect_primary_resolution();

        if is_wayland && which::which("grim").is_ok() {
            if let Ok(out) = Command::new("grim").args(["-t", "jpeg", "-q", "72", "-s", "0.75", "-"]).output() {
                if out.status.success() && !out.stdout.is_empty() {
                    return Ok((out.stdout, "image/jpeg", true));
                }
            }
            if let Ok(out) = Command::new("grim").args(["-t", "jpeg", "-q", "72", "-"]).output() {
                if out.status.success() && !out.stdout.is_empty() {
                    return Ok((out.stdout, "image/jpeg", true));
                }
            }
        }

        if is_wayland && which::which("gst-launch-1.0").is_ok() {
            let target_w = max_w.clamp(320, 1920);
            let target_h = max_h.clamp(240, 1080);
            let pipeline = format!(
                "pipewiresrc num-buffers=1 ! videoconvert ! videoscale ! video/x-raw,width={target_w},height={target_h} ! jpegenc quality=72 ! fdsink fd=1"
            );
            if let Ok(out) = Command::new("sh")
                .args(["-c", &format!("timeout 1.5 gst-launch-1.0 -q {pipeline}")])
                .output()
            {
                if out.status.success() && out.stdout.len() > 256 && out.stdout[0] == 0xFF && out.stdout[1] == 0xD8 {
                    return Ok((out.stdout, "image/jpeg", true));
                }
            }
        }

        if let Some(display) = std::env::var("DISPLAY").ok().filter(|d| !d.is_empty()) {
            if which::which("ffmpeg").is_ok() {
                let target_w = max_w.clamp(320, screen_w.max(320) as u32);
                let target_h = max_h.clamp(240, screen_h.max(240) as u32);
                let scale_filter = format!(
                    "scale=min(iw\\,{target_w}):min(ih\\,{target_h}):force_original_aspect_ratio=decrease"
                );
                let video_size = format!("{screen_w}x{screen_h}");
                if let Ok(out) = Command::new("ffmpeg")
                    .args([
                        "-loglevel",
                        "error",
                        "-f",
                        "x11grab",
                        "-video_size",
                        &video_size,
                        "-i",
                        &display,
                        "-vframes",
                        "1",
                        "-vf",
                        &scale_filter,
                        "-f",
                        "image2pipe",
                        "-vcodec",
                        "mjpeg",
                        "-q:v",
                        "6",
                        "-",
                    ])
                    .output()
                {
                    if out.status.success() && !out.stdout.is_empty() {
                        return Ok((out.stdout, "image/jpeg", true));
                    }
                }
            }
        }

        if which::which("gnome-screenshot").is_ok() {
            let tmp = std::env::temp_dir().join(format!("luxmc-cap-{}.png", std::process::id()));
            let ok = Command::new("gnome-screenshot")
                .args(["-f", tmp.to_string_lossy().as_ref()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                if let Ok(bytes) = std::fs::read(&tmp) {
                    let _ = std::fs::remove_file(&tmp);
                    if !bytes.is_empty() {
                        return Ok((bytes, "image/png", false));
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp);
        }

        if which::which("spectacle").is_ok() {
            let tmp = std::env::temp_dir().join(format!("luxmc-cap-{}.png", std::process::id()));
            let ok = Command::new("spectacle")
                .args(["-b", "-n", "-o", tmp.to_string_lossy().as_ref()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                if let Ok(bytes) = std::fs::read(&tmp) {
                    let _ = std::fs::remove_file(&tmp);
                    if !bytes.is_empty() {
                        return Ok((bytes, "image/png", false));
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp);
        }

        if !is_wayland && which::which("scrot").is_ok() {
            let tmp = std::env::temp_dir().join(format!("luxmc-cap-{}.jpg", std::process::id()));
            let ok = Command::new("scrot")
                .args(["-o", "-q", "75", tmp.to_string_lossy().as_ref()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                if let Ok(bytes) = std::fs::read(&tmp) {
                    let _ = std::fs::remove_file(&tmp);
                    if !bytes.is_empty() {
                        return Ok((bytes, "image/jpeg", false));
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp);
        }

        Err("Nenhuma ferramenta de captura encontrada no Linux (instale grim ou use o compartilhamento nativo do sistema)".into())
    }

    pub fn list_sources() -> Vec<CaptureSource> {
        let is_wayland = std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        let has_display = std::env::var("DISPLAY").map(|v| !v.is_empty()).unwrap_or(false);
        let has_tool = if is_wayland {
            which::which("grim").is_ok()
                || which::which("gst-launch-1.0").is_ok()
                || which::which("gnome-screenshot").is_ok()
                || which::which("spectacle").is_ok()
                || (has_display && which::which("ffmpeg").is_ok())
        } else {
            which::which("ffmpeg").is_ok()
                || which::which("gnome-screenshot").is_ok()
                || which::which("spectacle").is_ok()
                || which::which("scrot").is_ok()
        };
        if !has_tool {
            return Vec::new();
        }
        let (width, height) = detect_primary_resolution();
        let thumbnail = match capture_frame_bytes(320, 180) {
            Ok((bytes, mime, _)) => format!(
                "data:{mime};base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            ),
            Err(_) => String::new(),
        };
        vec![CaptureSource {
            id: "monitor:0".to_string(),
            name: "Tela Principal (Linux)".to_string(),
            kind: "monitor".to_string(),
            width,
            height,
            thumbnail,
        }]
    }

    pub fn capture_bmp_http_response_with_origin(
        _source_id: &str,
        max_w: u32,
        max_h: u32,
        keep_alive: bool,
        cors_origin: &str,
    ) -> Result<Vec<u8>, String> {
        let (bytes, mime, fast) = capture_frame_bytes(max_w, max_h)?;
        let conn = if keep_alive {
            "Connection: keep-alive\r\nKeep-Alive: timeout=15"
        } else {
            "Connection: close"
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: {cors_origin}\r\nAccess-Control-Expose-Headers: X-Frame-Fast\r\nVary: Origin\r\nCache-Control: no-store\r\nX-Frame-Fast: {}\r\n{conn}\r\n\r\n",
            bytes.len(),
            if fast { "1" } else { "0" }
        );
        let mut packet = Vec::with_capacity(header.len() + bytes.len());
        packet.extend_from_slice(header.as_bytes());
        packet.extend_from_slice(&bytes);
        Ok(packet)
    }
}

#[cfg(target_os = "windows")]
pub fn capture_bmp_http_response_with_origin(
    source_id: &str,
    max_w: u32,
    max_h: u32,
    keep_alive: bool,
    cors_origin: &str,
) -> Result<Vec<u8>, String> {
    win::capture_bmp_http_response_with_origin(source_id, max_w, max_h, keep_alive, cors_origin)
}

#[cfg(target_os = "linux")]
pub fn capture_bmp_http_response_with_origin(
    source_id: &str,
    max_w: u32,
    max_h: u32,
    keep_alive: bool,
    cors_origin: &str,
) -> Result<Vec<u8>, String> {
    linux::capture_bmp_http_response_with_origin(source_id, max_w, max_h, keep_alive, cors_origin)
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn capture_bmp_http_response_with_origin(
    _source_id: &str,
    _max_w: u32,
    _max_h: u32,
    _keep_alive: bool,
    _cors_origin: &str,
) -> Result<Vec<u8>, String> {
    Err("Captura nativa disponível apenas no Windows e Linux".into())
}

#[tauri::command]
pub async fn screen_capture_sources() -> AppResult<Vec<CaptureSource>> {
    #[cfg(target_os = "windows")]
    {
        let sources = tokio::task::spawn_blocking(win::list_sources)
            .await
            .map_err(|e| crate::error::AppError::InvalidState(e.to_string()))?;
        return Ok(sources);
    }
    #[cfg(target_os = "linux")]
    {
        let sources = tokio::task::spawn_blocking(linux::list_sources)
            .await
            .map_err(|e| crate::error::AppError::InvalidState(e.to_string()))?;
        return Ok(sources);
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Ok(Vec::new())
    }
}

#[tauri::command]
pub async fn screen_capture_hide_indicator() -> AppResult<u32> {
    #[cfg(target_os = "windows")]
    {
        let hidden = tokio::task::spawn_blocking(win::hide_sharing_indicator)
            .await
            .map_err(|e| crate::error::AppError::InvalidState(e.to_string()))?;
        return Ok(hidden);
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(0)
    }
}
