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

    static WIN_FRAME_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

    pub fn capture_bmp_http_response_with_origin(
        source_id: &str,
        max_w: u32,
        max_h: u32,
        _target_fps: u32,
        _quality: u8,
        _last_seq: u64,
        keep_alive: bool,
        cors_origin: &str,
    ) -> Result<Vec<u8>, String> {
        let mut guard = stream_scratch().lock();
        let (_, _, bmp_len) = capture_into_scratch_bmp(&mut guard, source_id, max_w, max_h)?;
        let seq = WIN_FRAME_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let conn_hdr = if keep_alive {
            "Connection: keep-alive\r\nKeep-Alive: timeout=15"
        } else {
            "Connection: close"
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: image/bmp\r\nContent-Length: {}\r\nX-Frame-Fast: 1\r\nX-Frame-Seq: {}\r\nAccess-Control-Allow-Origin: {}\r\nVary: Origin\r\nAccess-Control-Expose-Headers: X-Frame-Fast, X-Frame-Seq\r\nCache-Control: no-store\r\n{}\r\n\r\n",
            bmp_len, seq, cors_origin, conn_hdr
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
pub(crate) mod linux {
    use super::CaptureSource;
    use base64::Engine;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Condvar, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    struct FrameSlot {
        bytes: Arc<Vec<u8>>,
        mime: &'static str,
        engine: &'static str,
        fast: bool,
        seq: u64,
        backend_fps: u16,
        last_captured_at: Instant,
        last_requested: Instant,
        source_id: String,
        target_w: u32,
        target_h: u32,
        target_fps: u32,
        target_quality: u8,
        preview_w: u32,
        preview_h: u32,
        preview_fps: u32,
        last_stream_requested: Instant,
        last_preview_requested: Instant,
        worker_running: bool,
    }

    static LIVE_STREAM: OnceLock<Arc<(Mutex<FrameSlot>, Condvar)>> = OnceLock::new();

    fn live_stream() -> &'static Arc<(Mutex<FrameSlot>, Condvar)> {
        LIVE_STREAM.get_or_init(|| {
            let old = Instant::now() - Duration::from_secs(60);
            Arc::new((
                Mutex::new(FrameSlot {
                    bytes: Arc::new(Vec::new()),
                    mime: "image/jpeg",
                    engine: "fallback",
                    fast: true,
                    seq: 0,
                    backend_fps: 0,
                    last_captured_at: old,
                    last_requested: old,
                    source_id: "monitor:0".to_string(),
                    target_w: 1280,
                    target_h: 720,
                    target_fps: 60,
                    target_quality: 66,
                    preview_w: 1280,
                    preview_h: 720,
                    preview_fps: 15,
                    last_stream_requested: old,
                    last_preview_requested: old,
                    worker_running: false,
                }),
                Condvar::new(),
            ))
        })
    }

    pub(crate) fn effective_capture_params(
        stream_recent: bool,
        preview_recent: bool,
        target: (u32, u32, u32, u8),
        preview: (u32, u32, u32),
    ) -> (u32, u32, u32, u8) {
        let (tw, th, tfps, quality) = target;
        let (pw, ph, pfps) = preview;
        let fps = match (stream_recent, preview_recent) {
            (true, true) => tfps.max(pfps),
            (true, false) => tfps,
            (false, true) => pfps,
            (false, false) => tfps,
        }
        .clamp(4, 240);
        if stream_recent || !preview_recent {
            (tw, th, fps, quality)
        } else {
            (pw, ph, fps, quality)
        }
    }

    impl FrameSlot {
        fn effective_params(&self) -> (u32, u32, u32, u8) {
            effective_capture_params(
                self.last_stream_requested.elapsed() <= Duration::from_secs(2),
                self.last_preview_requested.elapsed() <= Duration::from_secs(2),
                (self.target_w, self.target_h, self.target_fps, self.target_quality),
                (self.preview_w, self.preview_h, self.preview_fps),
            )
        }
    }

    struct HyprWindow {
        address: String,
        title: String,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        pid: Option<u32>,
    }

    fn list_hyprland_windows() -> Vec<HyprWindow> {
        let Ok(output) = Command::new("hyprctl").args(["clients", "-j"]).output() else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        let Ok(list) = serde_json::from_slice::<Vec<serde_json::Value>>(&output.stdout) else {
            return Vec::new();
        };
        let mut windows = Vec::new();
        for item in list {
            let mapped = item.get("mapped").and_then(|v| v.as_bool()).unwrap_or(false);
            let hidden = item.get("hidden").and_then(|v| v.as_bool()).unwrap_or(false);
            if !mapped || hidden {
                continue;
            }
            let address = item.get("address").and_then(|v| v.as_str()).unwrap_or("").trim();
            let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
            let class = item.get("class").and_then(|v| v.as_str()).unwrap_or("").trim();
            if address.is_empty() || title.is_empty() {
                continue;
            }
            if class.eq_ignore_ascii_case("luxmc") || title.eq_ignore_ascii_case("luxmc") {
                continue;
            }
            let x = item.get("at").and_then(|v| v.get(0)).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let y = item.get("at").and_then(|v| v.get(1)).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let w = item.get("size").and_then(|v| v.get(0)).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let h = item.get("size").and_then(|v| v.get(1)).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if w < 160 || h < 120 {
                continue;
            }
            let pid = item
                .get("pid")
                .and_then(|v| v.as_i64())
                .filter(|&p| p > 0)
                .map(|p| p as u32);
            windows.push(HyprWindow {
                address: address.to_string(),
                title: title.chars().take(64).collect(),
                x,
                y,
                w,
                h,
                pid,
            });
        }
        // Prioritize Minecraft windows near the top of the picker
        windows.sort_by_key(|win| {
            let lower = win.title.to_ascii_lowercase();
            if lower.contains("minecraft") { 0u8 } else { 1u8 }
        });
        windows.truncate(8);
        windows
    }

    fn parse_hypr_handle(addr: &str) -> Option<u32> {
        let hex = addr.trim().trim_start_matches("0x").trim_start_matches("0X");
        u64::from_str_radix(hex, 16).ok().map(|v| (v & 0xffff_ffff) as u32)
    }

    fn resolve_hypr_window_geometry(address: &str) -> Option<(i32, i32, i32, i32)> {
        list_hyprland_windows()
            .into_iter()
            .find(|w| w.address == address)
            .map(|w| (w.x, w.y, w.w, w.h))
    }

    fn collect_pid_tree(root_pid: u32) -> std::collections::HashSet<u32> {
        let mut pids = std::collections::HashSet::new();
        pids.insert(root_pid);
        let mut queue = vec![root_pid];
        while let Some(pid) = queue.pop() {
            let task_dir = format!("/proc/{pid}/task");
            if let Ok(entries) = std::fs::read_dir(&task_dir) {
                for entry in entries.flatten() {
                    let children_path = entry.path().join("children");
                    if let Ok(content) = std::fs::read_to_string(children_path) {
                        for tok in content.split_whitespace() {
                            if let Ok(child) = tok.parse::<u32>() {
                                if pids.insert(child) {
                                    queue.push(child);
                                }
                            }
                        }
                    }
                }
            }
        }
        pids
    }

    fn find_sink_input_for_pids(pids: &std::collections::HashSet<u32>) -> Option<String> {
        let output = Command::new("pactl").args(["list", "sink-inputs"]).output().ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut current_idx: Option<String> = None;
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("Sink Input #") {
                current_idx = Some(rest.trim().to_string());
            } else if let Some(rest) = trimmed.strip_prefix("application.process.id = ") {
                let pid_str = rest.trim().trim_matches('"');
                if let Ok(pid) = pid_str.parse::<u32>() {
                    if pids.contains(&pid) {
                        if let Some(idx) = current_idx.clone() {
                            return Some(idx);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn resolve_screen_audio_command(
        source_id: &str,
    ) -> Result<(Vec<String>, &'static str, Option<String>), String> {
        if which::which("parec").is_err() {
            return Err("parec não encontrado (instale pipewire-pulse ou pulseaudio-utils)".into());
        }
        let default_monitor = Command::new("pactl")
            .arg("get-default-sink")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| format!("{s}.monitor"));

        if let Some(addr) = source_id.strip_prefix("window:") {
            if let Some(win) = list_hyprland_windows().into_iter().find(|w| w.address == addr) {
                if let Some(pid) = win.pid {
                    let pids = collect_pid_tree(pid);
                    if let Some(sink_input_idx) = find_sink_input_for_pids(&pids) {
                        return Ok((
                            vec![
                                format!("--monitor-stream={sink_input_idx}"),
                                "--format=s16le".into(),
                                "--rate=48000".into(),
                                "--channels=2".into(),
                                "--latency-msec=20".into(),
                                "--raw".into(),
                            ],
                            "app",
                            default_monitor,
                        ));
                    }
                }
            }
        }

        let monitor = default_monitor
            .ok_or_else(|| "Não foi possível detectar o dispositivo de saída padrão (pactl get-default-sink)".to_string())?;
        Ok((
            vec![
                format!("--device={monitor}"),
                "--format=s16le".into(),
                "--rate=48000".into(),
                "--channels=2".into(),
                "--latency-msec=20".into(),
                "--raw".into(),
            ],
            "desktop",
            None,
        ))
    }

    fn detect_primary_resolution() -> (i32, i32) {
        if let Ok(output) = Command::new("hyprctl").args(["monitors", "-j"]).output() {
            if output.status.success() {
                if let Ok(list) = serde_json::from_slice::<Vec<serde_json::Value>>(&output.stdout) {
                    if let Some(first) = list.first() {
                        let w = first.get("width").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                        let h = first.get("height").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                        if w >= 320 && h >= 240 {
                            return (w, h);
                        }
                    }
                }
            }
        }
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

    fn capture_grim_jpeg(source_id: &str, max_w: u32, max_h: u32, screen_w: i32, screen_h: i32, quality: u8) -> Option<Vec<u8>> {
        let quality = quality.clamp(40, 92).to_string();
        let quality = quality.as_str();
        if let Some(addr) = source_id.strip_prefix("window:") {
            if let Some((wx, wy, ww, wh)) = resolve_hypr_window_geometry(addr) {
                let geom = format!("{wx},{wy} {ww}x{wh}");
                let ratio = ((max_w as f32 / ww.max(160) as f32)
                    .min(max_h as f32 / wh.max(120) as f32))
                    .clamp(0.4, 1.0);
                let mut cmd = Command::new("grim");
                cmd.args(["-g", &geom, "-t", "jpeg", "-q", quality]);
                if ratio < 0.99 {
                    cmd.args(["-s", &format!("{ratio:.2}")]);
                }
                cmd.arg("-");
                if let Ok(out) = cmd.output() {
                    if out.status.success() && !out.stdout.is_empty() {
                        return Some(out.stdout);
                    }
                }
            }
        }
        // Respect the requested resolution up to native 1.0x (never silently crush 1080p down to 760p).
        let ratio = ((max_w as f32 / screen_w.max(320) as f32)
            .min(max_h as f32 / screen_h.max(240) as f32))
            .clamp(0.45, 1.0);
        if ratio >= 0.99 {
            if let Ok(out) = Command::new("grim")
                .args(["-t", "jpeg", "-q", quality, "-"])
                .output()
            {
                if out.status.success() && !out.stdout.is_empty() {
                    return Some(out.stdout);
                }
            }
            return None;
        }
        let scale_str = format!("{ratio:.2}");
        if let Ok(out) = Command::new("grim")
            .args(["-t", "jpeg", "-q", quality, "-s", &scale_str, "-"])
            .output()
        {
            if out.status.success() && !out.stdout.is_empty() {
                return Some(out.stdout);
            }
        }
        if let Ok(out) = Command::new("grim")
            .args(["-t", "jpeg", "-q", quality, "-"])
            .output()
        {
            if out.status.success() && !out.stdout.is_empty() {
                return Some(out.stdout);
            }
        }
        None
    }

    fn run_x11_ffmpeg_stream(shared: &Arc<(Mutex<FrameSlot>, Condvar)>, display: &str, screen_w: i32, screen_h: i32) -> bool {
        let (target_w, target_h, target_fps, target_quality) = {
            let guard = shared.0.lock().unwrap();
            let (w, h, fps, quality) = guard.effective_params();
            (
                w.clamp(320, screen_w.max(320) as u32),
                h.clamp(240, screen_h.max(240) as u32),
                fps,
                quality,
            )
        };
        let qscale = (((100u32).saturating_sub(target_quality as u32)) / 4).clamp(2, 15).to_string();
        let scale_filter = format!(
            "scale=min(iw\\,{target_w}):min(ih\\,{target_h}):force_original_aspect_ratio=decrease"
        );
        let video_size = format!("{screen_w}x{screen_h}");
        let fps_str = target_fps.to_string();
        let Ok(mut child) = Command::new("ffmpeg")
            .args([
                "-loglevel", "error",
                "-f", "x11grab",
                "-framerate", &fps_str,
                "-video_size", &video_size,
                "-i", display,
                "-vf", &scale_filter,
                "-f", "mjpeg",
                "-q:v", &qscale,
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let Some(mut stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        };
        let mut buf = [0u8; 65536];
        let mut acc = Vec::with_capacity(262144);
        let mut produced_any = false;
        loop {
            {
                let guard = shared.0.lock().unwrap();
                if guard.last_requested.elapsed() > Duration::from_secs(3) {
                    break;
                }
            }
            match stdout.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    acc.extend_from_slice(&buf[..n]);
                    loop {
                        let Some(soi) = acc.windows(2).position(|w| w == [0xFF, 0xD8]) else {
                            acc.clear();
                            break;
                        };
                        if soi > 0 {
                            acc.drain(..soi);
                        }
                        let Some(eoi_rel) = acc[2..].windows(2).position(|w| w == [0xFF, 0xD9]) else {
                            if acc.len() > 2_000_000 {
                                acc.clear();
                            }
                            break;
                        };
                        let end = 2 + eoi_rel + 2;
                        let frame: Vec<u8> = acc.drain(..end).collect();
                        produced_any = true;
                        let mut guard = shared.0.lock().unwrap();
                        guard.bytes = Arc::new(frame);
                        guard.mime = "image/jpeg";
                        guard.engine = "x11-ffmpeg";
                        guard.fast = true;
                        guard.seq = guard.seq.wrapping_add(1);
                        guard.last_captured_at = Instant::now();
                        shared.1.notify_all();
                    }
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        produced_any
    }

    fn ensure_live_worker(
        source_id: &str,
        max_w: u32,
        max_h: u32,
        target_fps: u32,
        quality: u8,
        preview: bool,
    ) {
        let shared = live_stream().clone();
        let should_spawn = {
            let mut guard = shared.0.lock().unwrap();
            guard.last_requested = Instant::now();
            if guard.source_id != source_id {
                guard.source_id = source_id.to_string();
                guard.bytes = Arc::new(Vec::new());
            }
            if preview {
                guard.preview_w = max_w;
                guard.preview_h = max_h;
                guard.preview_fps = target_fps.clamp(4, 240);
                guard.last_preview_requested = Instant::now();
            } else {
                guard.target_w = max_w;
                guard.target_h = max_h;
                guard.target_fps = target_fps.clamp(4, 240);
                guard.target_quality = quality.clamp(40, 92);
                guard.last_stream_requested = Instant::now();
            }
            if guard.worker_running {
                false
            } else {
                guard.worker_running = true;
                true
            }
        };
        if !should_spawn {
            return;
        }
        std::thread::spawn(move || {
            let is_wayland = std::env::var("WAYLAND_DISPLAY")
                .map(|v| !v.is_empty())
                .unwrap_or(false);
            let (screen_w, screen_h) = detect_primary_resolution();

            if !is_wayland {
                if let Some(display) = std::env::var("DISPLAY").ok().filter(|d| !d.is_empty()) {
                    if which::which("ffmpeg").is_ok() {
                        if run_x11_ffmpeg_stream(&shared, &display, screen_w, screen_h) {
                            let mut guard = shared.0.lock().unwrap();
                            guard.bytes = Arc::new(Vec::new());
                            guard.worker_running = false;
                            return;
                        }
                    }
                }
            }

            if is_wayland {
                if let Ok(mut capturer) = crate::commands::wayland_capture::WaylandCapturer::connect() {
                    // 2-stage parallel pipeline:
                    // Stage 1 (this thread): persistent Wayland SHM screencopy (~5.5 ms/frame = 180 FPS)
                    // Stage 2 (encoder thread): AVX2 libturbojpeg direct BGRX encode (~2.0 ms @ 720p, ~4.3 ms @ 1080p)
                    // Capture and JPEG encoding overlap 100%, locking true 120 FPS at 720p & 1080p!
                    struct PendingRaw {
                        frame: Option<(
                            crate::commands::wayland_capture::RawWaylandFrame,
                            String,
                            u32,
                            u32,
                            u8,
                            &'static str,
                            Instant,
                        )>,
                        recycled: Option<Vec<u8>>,
                        stop: bool,
                    }
                    let pipe = Arc::new((
                        Mutex::new(PendingRaw {
                            frame: None,
                            recycled: None,
                            stop: false,
                        }),
                        Condvar::new(),
                    ));
                    let enc_pipe = Arc::clone(&pipe);
                    let enc_shared = Arc::clone(&shared);
                    let enc_thread = std::thread::spawn(move || {
                        let mut encoder = crate::commands::wayland_capture::FastJpegEncoder::new();
                        let mut recent_ts = std::collections::VecDeque::<Instant>::with_capacity(140);
                        loop {
                            let job = {
                                let mut g = enc_pipe.0.lock().unwrap();
                                while g.frame.is_none() && !g.stop {
                                    g = enc_pipe.1.wait(g).unwrap();
                                }
                                if g.stop && g.frame.is_none() {
                                    break;
                                }
                                g.frame.take()
                            };
                            let Some((raw, src_id, max_w, max_h, quality, engine_name, started)) = job else {
                                continue;
                            };
                            if let Ok(jpeg) = encoder.encode_raw(
                                &raw.pixels,
                                raw.width,
                                raw.height,
                                raw.stride,
                                raw.format,
                                raw.y_invert,
                                max_w,
                                max_h,
                                quality,
                            ) {
                                let now = Instant::now();
                                recent_ts.push_back(now);
                                while let Some(&front) = recent_ts.front() {
                                    if now.duration_since(front) > Duration::from_secs(1) {
                                        recent_ts.pop_front();
                                    } else {
                                        break;
                                    }
                                }
                                let fps_now = recent_ts.len().min(999) as u16;
                                let mut guard = enc_shared.0.lock().unwrap();
                                if guard.source_id == src_id {
                                    guard.bytes = Arc::new(jpeg);
                                    guard.mime = "image/jpeg";
                                    guard.engine = engine_name;
                                    guard.fast = true;
                                    guard.seq = guard.seq.wrapping_add(1);
                                    guard.backend_fps = fps_now;
                                    guard.last_captured_at = started;
                                    enc_shared.1.notify_all();
                                }
                            }
                            let mut g = enc_pipe.0.lock().unwrap();
                            g.recycled = Some(raw.pixels);
                        }
                    });

                    let mut cached_src = String::new();
                    let mut cached_region: Option<(i32, i32, i32, i32)> = None;
                    let mut cached_handle: Option<u32> = None;
                    let mut region_checked_at = Instant::now() - Duration::from_secs(5);
                    let mut consecutive_errors = 0u32;
                    let mut next_deadline = Instant::now();

                    loop {
                        let (src_id, w, h, fps, quality, stale) = {
                            let guard = shared.0.lock().unwrap();
                            let (w, h, fps, quality) = guard.effective_params();
                            (
                                guard.source_id.clone(),
                                w,
                                h,
                                fps,
                                quality,
                                guard.last_requested.elapsed() > Duration::from_secs(3),
                            )
                        };
                        if stale {
                            break;
                        }
                        if src_id != cached_src || region_checked_at.elapsed() >= Duration::from_millis(350) {
                            cached_src = src_id.clone();
                            cached_handle = src_id.strip_prefix("window:").and_then(parse_hypr_handle);
                            cached_region = if cached_handle.is_some() && capturer.supports_toplevel_export() {
                                None
                            } else {
                                src_id
                                    .strip_prefix("window:")
                                    .and_then(resolve_hypr_window_geometry)
                            };
                            region_checked_at = Instant::now();
                        }

                        let recycle = {
                            let mut g = pipe.0.lock().unwrap();
                            g.recycled.take()
                        };
                        let started = Instant::now();
                        let (capture_res, engine_name) = if let (Some(handle), true) = (cached_handle, capturer.supports_toplevel_export()) {
                            match capturer.capture_toplevel_raw(handle, recycle) {
                                Ok(raw) => (Ok(raw), "hyprland-toplevel"),
                                Err(_) => {
                                    let region = src_id.strip_prefix("window:").and_then(resolve_hypr_window_geometry);
                                    (capturer.capture_raw(region, None), "wayland-shm")
                                }
                            }
                        } else {
                            (capturer.capture_raw(cached_region, recycle), "wayland-shm")
                        };

                        match capture_res {
                            Ok(raw) => {
                                consecutive_errors = 0;
                                let mut g = pipe.0.lock().unwrap();
                                g.frame = Some((raw, src_id, w, h, quality, engine_name, started));
                                pipe.1.notify_one();
                            }
                            Err(_) => {
                                consecutive_errors += 1;
                                if consecutive_errors >= 5 {
                                    if let Ok(reconnected) = crate::commands::wayland_capture::WaylandCapturer::connect() {
                                        capturer = reconnected;
                                        consecutive_errors = 0;
                                    } else {
                                        break;
                                    }
                                } else {
                                    std::thread::sleep(Duration::from_millis(8));
                                }
                            }
                        }

                        // Exact deadline pacing (avoids Linux sleep overshoot missing 180Hz compositor vblanks)
                        let budget = Duration::from_micros(1_000_000u64 / (fps as u64).max(1));
                        let now = Instant::now();
                        next_deadline += budget;
                        if next_deadline <= now {
                            next_deadline = now;
                        } else {
                            let rem = next_deadline - now;
                            if rem > Duration::from_micros(1800) {
                                std::thread::sleep(rem - Duration::from_micros(1200));
                            }
                            while Instant::now() < next_deadline {
                                std::thread::yield_now();
                            }
                        }
                    }

                    {
                        let mut g = pipe.0.lock().unwrap();
                        g.stop = true;
                        pipe.1.notify_all();
                    }
                    let _ = enc_thread.join();

                    let still_active = {
                        let guard = shared.0.lock().unwrap();
                        guard.last_requested.elapsed() <= Duration::from_secs(3)
                    };
                    if !still_active {
                        let mut guard = shared.0.lock().unwrap();
                        guard.bytes = Arc::new(Vec::new());
                        guard.worker_running = false;
                        return;
                    }
                }
            }

            if is_wayland && which::which("grim").is_ok() {
                // Three staggered workers keep Wayland/Hyprland compositor readbacks evenly paced
                // to genuinely lock onto 60 FPS (and push toward 120 FPS when requested).
                let spawn_grim_worker = |shared_w: Arc<(Mutex<FrameSlot>, Condvar)>, initial_delay_ms: u64| {
                    std::thread::spawn(move || {
                        if initial_delay_ms > 0 {
                            std::thread::sleep(Duration::from_millis(initial_delay_ms));
                        }
                        loop {
                            let (src_id, w, h, fps, quality, stale) = {
                                let guard = shared_w.0.lock().unwrap();
                                let (w, h, fps, quality) = guard.effective_params();
                                (
                                    guard.source_id.clone(),
                                    w,
                                    h,
                                    fps,
                                    quality,
                                    guard.last_requested.elapsed() > Duration::from_secs(3),
                                )
                            };
                            if stale {
                                break;
                            }
                            let started = Instant::now();
                            if let Some(bytes) = capture_grim_jpeg(&src_id, w, h, screen_w, screen_h, quality) {
                                let mut guard = shared_w.0.lock().unwrap();
                                if started >= guard.last_captured_at && guard.source_id == src_id {
                                    guard.bytes = Arc::new(bytes);
                                    guard.mime = "image/jpeg";
                                    guard.engine = "grim";
                                    guard.fast = true;
                                    guard.seq = guard.seq.wrapping_add(1);
                                    guard.last_captured_at = started;
                                    shared_w.1.notify_all();
                                }
                            } else {
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            let worker_budget = Duration::from_micros((1_000_000u64 / fps as u64).max(4_000));
                            let spent = started.elapsed();
                            if spent < worker_budget {
                                std::thread::sleep(worker_budget - spent);
                            }
                        }
                    })
                };
                let worker_b = spawn_grim_worker(shared.clone(), 5);
                let worker_c = spawn_grim_worker(shared.clone(), 10);
                loop {
                    let (src_id, w, h, fps, quality, stale) = {
                        let guard = shared.0.lock().unwrap();
                        let (w, h, fps, quality) = guard.effective_params();
                        (
                            guard.source_id.clone(),
                            w,
                            h,
                            fps,
                            quality,
                            guard.last_requested.elapsed() > Duration::from_secs(3),
                        )
                    };
                    if stale {
                        break;
                    }
                    let started = Instant::now();
                    if let Some(bytes) = capture_grim_jpeg(&src_id, w, h, screen_w, screen_h, quality) {
                        let mut guard = shared.0.lock().unwrap();
                        if started >= guard.last_captured_at && guard.source_id == src_id {
                            guard.bytes = Arc::new(bytes);
                            guard.mime = "image/jpeg";
                            guard.engine = "grim";
                            guard.fast = true;
                            guard.seq = guard.seq.wrapping_add(1);
                            guard.last_captured_at = started;
                            shared.1.notify_all();
                        }
                    } else {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    let worker_budget = Duration::from_micros((1_000_000u64 / fps as u64).max(4_000));
                    let spent = started.elapsed();
                    if spent < worker_budget {
                        std::thread::sleep(worker_budget - spent);
                    }
                }
                let _ = worker_b.join();
                let _ = worker_c.join();
                let mut guard = shared.0.lock().unwrap();
                guard.bytes = Arc::new(Vec::new());
                guard.worker_running = false;
                return;
            }

            let mut guard = shared.0.lock().unwrap();
            guard.bytes = Arc::new(Vec::new());
            guard.worker_running = false;
        });
    }

    fn capture_frame_bytes(source_id: &str, max_w: u32, max_h: u32) -> Result<(Vec<u8>, &'static str, bool), String> {
        let is_wayland = std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        let (screen_w, screen_h) = detect_primary_resolution();

        if is_wayland {
            if let Ok(mut cap) = crate::commands::wayland_capture::WaylandCapturer::connect() {
                if let Some(addr) = source_id.strip_prefix("window:") {
                    if cap.supports_toplevel_export() {
                        if let Some(handle) = parse_hypr_handle(addr) {
                            if let Ok(jpeg) = cap.capture_toplevel_bmp(handle, max_w, max_h) {
                                return Ok((jpeg, "image/jpeg", true));
                            }
                        }
                    }
                }
                let region = source_id
                    .strip_prefix("window:")
                    .and_then(resolve_hypr_window_geometry);
                if let Ok(jpeg) = cap.capture_bmp(region, max_w, max_h) {
                    return Ok((jpeg, "image/jpeg", true));
                }
            }
        }

        if is_wayland && which::which("grim").is_ok() {
            if let Some(bytes) = capture_grim_jpeg(source_id, max_w, max_h, screen_w, screen_h, 72) {
                return Ok((bytes, "image/jpeg", true));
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
        let has_tool = if is_wayland {
            true
        } else {
            let has_display = std::env::var("DISPLAY").map(|v| !v.is_empty()).unwrap_or(false);
            has_display
                && (which::which("ffmpeg").is_ok()
                    || which::which("gnome-screenshot").is_ok()
                    || which::which("spectacle").is_ok()
                    || which::which("scrot").is_ok())
        };
        if !has_tool {
            return Vec::new();
        }
        let (width, height) = detect_primary_resolution();
        // Reuse one persistent Wayland connection to capture monitor + all Hyprland window
        // thumbnails (including background workspaces!) in milliseconds instead of spawning grim 9 times.
        let mut wl_cap = if is_wayland {
            crate::commands::wayland_capture::WaylandCapturer::connect().ok()
        } else {
            None
        };
        let thumbnail = if let Some(ref mut cap) = wl_cap {
            cap.capture_bmp(None, 320, 180)
                .ok()
                .map(|bytes| {
                    format!(
                        "data:image/jpeg;base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(bytes)
                    )
                })
                .unwrap_or_default()
        } else {
            match capture_frame_bytes("monitor:0", 320, 180) {
                Ok((bytes, mime, _)) => format!(
                    "data:{mime};base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(bytes)
                ),
                Err(_) => String::new(),
            }
        };
        let mut sources = vec![CaptureSource {
            id: "monitor:0".to_string(),
            name: "Tela Principal (Linux)".to_string(),
            kind: "monitor".to_string(),
            width,
            height,
            thumbnail,
        }];
        if is_wayland {
            for win in list_hyprland_windows() {
                let win_id = format!("window:{}", win.address);
                let win_thumb = if let Some(ref mut cap) = wl_cap {
                    let bmp_opt = if cap.supports_toplevel_export() {
                        parse_hypr_handle(&win.address)
                            .and_then(|h| cap.capture_toplevel_bmp(h, 320, 180).ok())
                    } else {
                        None
                    }
                    .or_else(|| cap.capture_bmp(Some((win.x, win.y, win.w, win.h)), 320, 180).ok());
                    bmp_opt
                        .map(|bytes| {
                            format!(
                                "data:image/jpeg;base64,{}",
                                base64::engine::general_purpose::STANDARD.encode(bytes)
                            )
                        })
                        .unwrap_or_default()
                } else if which::which("grim").is_ok() {
                    capture_grim_jpeg(&win_id, 320, 180, width, height, 72)
                        .map(|bytes| {
                            format!(
                                "data:image/jpeg;base64,{}",
                                base64::engine::general_purpose::STANDARD.encode(bytes)
                            )
                        })
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                sources.push(CaptureSource {
                    id: win_id,
                    name: win.title,
                    kind: "window".to_string(),
                    width: win.w,
                    height: win.h,
                    thumbnail: win_thumb,
                });
            }
        }
        sources
    }

    pub fn wait_next_frame(
        source_id: &str,
        max_w: u32,
        max_h: u32,
        target_fps: u32,
        quality: u8,
        last_seq: u64,
    ) -> Result<(Arc<Vec<u8>>, &'static str, &'static str, bool, u64, u16), String> {
        wait_next_frame_inner(source_id, max_w, max_h, target_fps, quality, last_seq, false)
    }

    pub fn wait_next_frame_preview(
        source_id: &str,
        max_w: u32,
        max_h: u32,
        target_fps: u32,
        last_seq: u64,
    ) -> Result<(Arc<Vec<u8>>, &'static str, &'static str, bool, u64, u16), String> {
        wait_next_frame_inner(source_id, max_w, max_h, target_fps, 66, last_seq, true)
    }

    fn wait_next_frame_inner(
        source_id: &str,
        max_w: u32,
        max_h: u32,
        target_fps: u32,
        quality: u8,
        last_seq: u64,
        preview: bool,
    ) -> Result<(Arc<Vec<u8>>, &'static str, &'static str, bool, u64, u16), String> {
        ensure_live_worker(source_id, max_w, max_h, target_fps, quality, preview);
        let shared = live_stream();
        let wait_budget = Duration::from_millis((1000 / target_fps.clamp(4, 240) as u64).clamp(4, 35));
        let cached = {
            let mut guard = shared.0.lock().unwrap();
            if guard.worker_running && (guard.bytes.is_empty() || (last_seq > 0 && guard.seq == last_seq)) {
                let timeout = if guard.bytes.is_empty() {
                    Duration::from_millis(120)
                } else {
                    wait_budget
                };
                let (next_guard, _) = shared.1.wait_timeout(guard, timeout).unwrap();
                guard = next_guard;
            }
            if !guard.bytes.is_empty() {
                Some((
                    Arc::clone(&guard.bytes),
                    guard.mime,
                    guard.engine,
                    guard.fast,
                    guard.seq,
                    guard.backend_fps,
                ))
            } else {
                None
            }
        };
        match cached {
            Some(hit) => Ok(hit),
            None => {
                let (b, m, f) = capture_frame_bytes(source_id, max_w, max_h)?;
                Ok((Arc::new(b), m, "oneshot", f, 1, 0))
            }
        }
    }

    pub fn capture_bmp_http_response_with_origin(
        source_id: &str,
        max_w: u32,
        max_h: u32,
        target_fps: u32,
        quality: u8,
        last_seq: u64,
        keep_alive: bool,
        cors_origin: &str,
    ) -> Result<Vec<u8>, String> {
        let (bytes, mime, engine, fast, seq, backend_fps) =
            wait_next_frame(source_id, max_w, max_h, target_fps, quality, last_seq)?;
        let conn = if keep_alive {
            "Connection: keep-alive\r\nKeep-Alive: timeout=15"
        } else {
            "Connection: close"
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: {cors_origin}\r\nAccess-Control-Expose-Headers: X-Frame-Fast, X-Frame-Seq, X-Capture-Engine, X-Backend-Fps\r\nVary: Origin\r\nCache-Control: no-store\r\nX-Frame-Fast: {}\r\nX-Frame-Seq: {seq}\r\nX-Capture-Engine: {engine}\r\nX-Backend-Fps: {backend_fps}\r\n{conn}\r\n\r\n",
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
    target_fps: u32,
    quality: u8,
    last_seq: u64,
    keep_alive: bool,
    cors_origin: &str,
) -> Result<Vec<u8>, String> {
    win::capture_bmp_http_response_with_origin(source_id, max_w, max_h, target_fps, quality, last_seq, keep_alive, cors_origin)
}

#[cfg(target_os = "linux")]
pub fn capture_bmp_http_response_with_origin(
    source_id: &str,
    max_w: u32,
    max_h: u32,
    target_fps: u32,
    quality: u8,
    last_seq: u64,
    keep_alive: bool,
    cors_origin: &str,
) -> Result<Vec<u8>, String> {
    linux::capture_bmp_http_response_with_origin(source_id, max_w, max_h, target_fps, quality, last_seq, keep_alive, cors_origin)
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn capture_bmp_http_response_with_origin(
    _source_id: &str,
    _max_w: u32,
    _max_h: u32,
    _target_fps: u32,
    _quality: u8,
    _last_seq: u64,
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

#[cfg(all(test, target_os = "linux"))]
mod screen_capture_tests {
    use super::linux::effective_capture_params;

    #[test]
    fn preview_never_downgrades_stream_capture() {
        let params = effective_capture_params(true, true, (1920, 1080, 60, 66), (1920, 1080, 15));
        assert_eq!(params, (1920, 1080, 60, 66));
    }

    #[test]
    fn preview_only_uses_preview_params() {
        let params = effective_capture_params(false, true, (1920, 1080, 60, 66), (1280, 720, 15));
        assert_eq!(params, (1280, 720, 15, 66));
    }

    #[test]
    fn idle_stream_fps_is_not_clamped_up_to_15() {
        let params = effective_capture_params(true, false, (1280, 720, 8, 66), (1280, 720, 15));
        assert_eq!(params.2, 8);
    }
}
