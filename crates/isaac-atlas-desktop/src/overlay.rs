//! 无侵入式游戏覆盖层 Win32 控制器：自动追踪 `isaac-ng.exe` 客户区、置顶透明与鼠标穿透切换、焦点归还与独占全屏检测。

use std::fs;
use std::path::{Path, PathBuf};

/// 游戏主窗口在屏幕上的客户区位置与状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameWindowInfo {
    pub hwnd: isize,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_minimized: bool,
    pub is_foreground: bool,
}

/// 定位当前正在运行的《以撒的结合》（`isaac-ng.exe`）可见主窗口。
pub fn find_isaac_window() -> Option<GameWindowInfo> {
    #[cfg(not(windows))]
    {
        None
    }
    #[cfg(windows)]
    {
        use std::ffi::c_void;

        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

        #[repr(C)]
        #[derive(Default)]
        struct Rect {
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        }

        #[repr(C)]
        #[derive(Default)]
        struct Point {
            x: i32,
            y: i32,
        }

        #[link(name = "user32")]
        extern "system" {
            fn EnumWindows(
                lp_enum_func: extern "system" fn(isize, isize) -> i32,
                lparam: isize,
            ) -> i32;
            fn IsWindowVisible(hwnd: isize) -> i32;
            fn IsIconic(hwnd: isize) -> i32;
            fn GetForegroundWindow() -> isize;
            fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
            fn GetClientRect(hwnd: isize, rect: *mut Rect) -> i32;
            fn ClientToScreen(hwnd: isize, pt: *mut Point) -> i32;
        }

        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
            fn QueryFullProcessImageNameW(
                process: isize,
                flags: u32,
                exe_name: *mut u16,
                size: *mut u32,
            ) -> i32;
            fn CloseHandle(handle: isize) -> i32;
        }

        struct SearchCtx {
            found: Option<GameWindowInfo>,
        }

        extern "system" fn enum_cb(hwnd: isize, lparam: isize) -> i32 {
            unsafe {
                if IsWindowVisible(hwnd) == 0 {
                    return 1;
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid == 0 {
                    return 1;
                }
                let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if hproc == 0 {
                    return 1;
                }
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut len);
                CloseHandle(hproc);
                if ok == 0 || len == 0 {
                    return 1;
                }
                let exe_path = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
                if !exe_path.ends_with("isaac-ng.exe") {
                    return 1;
                }

                let mut rc = Rect::default();
                if GetClientRect(hwnd, &mut rc) == 0 {
                    return 1;
                }
                let w = rc.right - rc.left;
                let h = rc.bottom - rc.top;
                if w < 200 || h < 150 {
                    return 1;
                }
                let mut tl = Point { x: 0, y: 0 };
                ClientToScreen(hwnd, &mut tl);
                let fg = GetForegroundWindow();
                let ctx = &mut *(lparam as *mut SearchCtx);
                ctx.found = Some(GameWindowInfo {
                    hwnd,
                    x: tl.x,
                    y: tl.y,
                    width: w,
                    height: h,
                    is_minimized: IsIconic(hwnd) != 0,
                    is_foreground: fg == hwnd,
                });
                let _ = c_void::from;
                0
            }
        }

        let mut ctx = SearchCtx { found: None };
        unsafe {
            EnumWindows(enum_cb, (&mut ctx as *mut SearchCtx) as isize);
        }
        ctx.found
    }
}

/// 查找指定标题的窗口句柄。
#[cfg(windows)]
fn find_hwnd_by_title(title: &str) -> Option<isize> {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
    }
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd == 0 {
        None
    } else {
        Some(hwnd)
    }
}

/// 为覆层窗口设置置顶、半透明、以及穿透态（`click_through=true` 时鼠标与焦点完全穿透给游戏）。
pub fn configure_overlay_window(
    title: &str,
    click_through: bool,
    opacity_percent: u8,
    topmost: bool,
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (title, click_through, opacity_percent, topmost);
        false
    }
    #[cfg(windows)]
    {
        const GWL_EXSTYLE: i32 = -20;
        const WS_EX_LAYERED: isize = 0x0008_0000;
        const WS_EX_TRANSPARENT: isize = 0x0000_0020;
        const WS_EX_NOACTIVATE: isize = 0x0800_0000;
        const LWA_ALPHA: u32 = 0x0000_0002;
        const HWND_TOPMOST: isize = -1;
        const HWND_NOTOPMOST: isize = -2;
        const SWP_NOMOVE: u32 = 0x0002;
        const SWP_NOSIZE: u32 = 0x0001;
        const SWP_NOACTIVATE: u32 = 0x0010;
        const SWP_FRAMECHANGED: u32 = 0x0020;

        #[link(name = "user32")]
        extern "system" {
            fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
            fn SetWindowLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
            fn SetLayeredWindowAttributes(hwnd: isize, cr_key: u32, alpha: u8, flags: u32) -> i32;
            fn SetWindowPos(
                hwnd: isize,
                insert_after: isize,
                x: i32,
                y: i32,
                cx: i32,
                cy: i32,
                flags: u32,
            ) -> i32;
        }

        let Some(hwnd) = find_hwnd_by_title(title) else {
            return false;
        };
        unsafe {
            let mut ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            ex |= WS_EX_LAYERED;
            if click_through {
                ex |= WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
            } else {
                ex &= !(WS_EX_TRANSPARENT | WS_EX_NOACTIVATE);
            }
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
            let alpha = ((opacity_percent.clamp(35, 100) as u32 * 255) / 100) as u8;
            SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);

            let z = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            SetWindowPos(
                hwnd,
                z,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            ) != 0
        }
    }
}

/// 将覆层窗口自动贴附到指定屏幕坐标（如游戏窗口右上角）；`activate=true` 时呼出交互焦点。
pub fn dock_overlay_window(
    title: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    activate: bool,
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (title, x, y, w, h, activate);
        false
    }
    #[cfg(windows)]
    {
        const HWND_TOPMOST: isize = -1;
        const SWP_NOACTIVATE: u32 = 0x0010;
        const SWP_SHOWWINDOW: u32 = 0x0040;

        #[link(name = "user32")]
        extern "system" {
            fn SetWindowPos(
                hwnd: isize,
                insert_after: isize,
                x: i32,
                y: i32,
                cx: i32,
                cy: i32,
                flags: u32,
            ) -> i32;
            fn SetForegroundWindow(hwnd: isize) -> i32;
        }

        let Some(hwnd) = find_hwnd_by_title(title) else {
            return false;
        };
        unsafe {
            let flags = if activate {
                SWP_SHOWWINDOW
            } else {
                SWP_NOACTIVATE | SWP_SHOWWINDOW
            };
            let ok = SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, flags) != 0;
            if activate {
                SetForegroundWindow(hwnd);
            }
            ok
        }
    }
}

/// 将前台焦点安全归还给游戏窗口（用于手柄按 ○ / B 退出交互覆层后立刻恢复操控以撒）。
pub fn restore_focus_to_isaac(game_hwnd: Option<isize>) -> bool {
    #[cfg(not(windows))]
    {
        let _ = game_hwnd;
        false
    }
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SetForegroundWindow(hwnd: isize) -> i32;
        }
        let target = game_hwnd.or_else(|| find_isaac_window().map(|g| g.hwnd));
        if let Some(h) = target {
            unsafe { SetForegroundWindow(h) != 0 }
        } else {
            false
        }
    }
}

/// 检查《忏悔+》`options.ini` 是否开启了独占全屏（`UseExclusiveFullscreen=1`）。
pub fn check_options_ini_exclusive_fullscreen() -> Option<(PathBuf, bool)> {
    let docs = dirs::document_dir()?;
    let opt = docs
        .join("My Games")
        .join("Binding of Isaac Repentance+")
        .join("options.ini");
    if !opt.is_file() {
        return None;
    }
    let text = fs::read_to_string(&opt).ok()?;
    let exclusive = text
        .lines()
        .any(|l| l.trim().eq_ignore_ascii_case("UseExclusiveFullscreen=1"));
    Some((opt, exclusive))
}

/// 将 `options.ini` 中的 `UseExclusiveFullscreen=1` 安全切换为 `0`（无边框全屏，兼容游戏内覆盖层）。
pub fn disable_exclusive_fullscreen_in_options_ini(path: &Path) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("读取 options.ini 失败：{e}"))?;
    let mut lines: Vec<String> = Vec::new();
    let mut replaced = false;
    for line in text.lines() {
        if line.trim().to_ascii_lowercase().starts_with("useexclusivefullscreen=") {
            lines.push("UseExclusiveFullscreen=0".into());
            replaced = true;
        } else {
            lines.push(line.to_string());
        }
    }
    if !replaced {
        lines.push("UseExclusiveFullscreen=0".into());
    }
    let out = lines.join("\r\n") + "\r\n";
    fs::write(path, out.as_bytes()).map_err(|e| format!("写入 options.ini 失败：{e}"))?;
    Ok(())
}
