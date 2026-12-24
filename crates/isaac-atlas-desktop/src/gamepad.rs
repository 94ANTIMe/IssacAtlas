//! 原生 Windows 双引擎手柄驱动：有线 DualSense (PS5 / DS5 USB HID) + XInput，外加全局键盘热键 Alt+I。
//!
//! - 零额外第三方 Crate 依赖，纯 Win32 系统 DLL（`setupapi.dll` / `hid.dll` / `xinput1_4.dll` / `user32.dll`）。
//! - 有线 DS5 以 `FILE_SHARE_READ | FILE_SHARE_WRITE` 共享只读打开，不与游戏本体或 Steam Input 抢占设备。
//! - 专属呼出组合键：**先长按 R1 (≥200ms) 再按 L1**（兼容 XInput 的先长按 RB 再按 LB；键盘备用 `Alt+I`）。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 手柄 / 快捷呼出产生的语义化操控动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamepadAction {
    /// 先长按 R1 (≥200ms) 再按 L1（或键盘 Alt+I）：呼出 / 收起游戏内交互覆层
    ToggleOverlay,
    Up,
    Down,
    Left,
    Right,
    /// DS5 ✕ / Xbox A：确认 / 打开详情 / 切换状态
    Confirm,
    /// DS5 ○ / Xbox B：返回 / 关闭弹窗 / 退回游戏
    Back,
    /// DS5 □ / Xbox X：快捷置顶目标 / 切换雷达视图
    ActionX,
    /// DS5 △ / Xbox Y：切换主题 / 刷新操作
    ActionY,
    /// DS5 L1 / Xbox LB：上一标签 / 上一页
    PrevTab,
    /// DS5 R1 短按 / Xbox RB 短按：下一标签 / 下一页
    NextTab,
    /// 右摇杆上推
    ScrollUp,
    /// 右摇杆下推
    ScrollDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamepadKind {
    DualSenseWired,
    XInput,
}

impl GamepadKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            GamepadKind::DualSenseWired => "已连接有线 DS5",
            GamepadKind::XInput => "已连接 XInput 手柄",
        }
    }
}

#[derive(Default)]
struct GamepadShared {
    connected: Option<GamepadKind>,
    queue: VecDeque<GamepadAction>,
    r1_holding: bool,
}

/// 线程安全的手柄服务句柄，由桌面端主视图轮询消费动作。
#[derive(Clone)]
pub struct GamepadService {
    shared: Arc<Mutex<GamepadShared>>,
}

impl GamepadService {
    pub fn start() -> Self {
        let shared = Arc::new(Mutex::new(GamepadShared::default()));
        #[cfg(windows)]
        {
            let shared_bg = shared.clone();
            std::thread::Builder::new()
                .name("isaac-atlas-gamepad".into())
                .spawn(move || win_gamepad_loop(shared_bg))
                .ok();
        }
        Self { shared }
    }

    pub fn connected_kind(&self) -> Option<GamepadKind> {
        self.shared.lock().ok().and_then(|s| s.connected)
    }

    pub fn is_r1_holding(&self) -> bool {
        self.shared.lock().map(|s| s.r1_holding).unwrap_or(false)
    }

    pub fn drain_actions(&self) -> Vec<GamepadAction> {
        let Ok(mut guard) = self.shared.lock() else {
            return Vec::new();
        };
        guard.queue.drain(..).collect()
    }
}

/// 归一化后的瞬时手柄按钮状态（同时适用于有线 DS5 与 XInput）。
#[derive(Debug, Clone, Copy, Default)]
pub struct RawPadSnapshot {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,  // DS5 Cross / Xbox A
    pub back: bool,     // DS5 Circle / Xbox B
    pub action_x: bool, // DS5 Square / Xbox X
    pub action_y: bool, // DS5 Triangle / Xbox Y
    pub l1: bool,       // DS5 L1 / Xbox LB
    pub r1: bool,       // DS5 R1 / Xbox RB
    pub scroll_up: bool,
    pub scroll_down: bool,
}

/// 解析 DualSense (PS5) USB HID 输入报告（Report ID `0x01`，64 字节，按 Linux `hid-playstation.c` 规范）。
pub fn parse_dualsense_usb_report(buf: &[u8]) -> Option<RawPadSnapshot> {
    if buf.len() < 11 || buf[0] != 0x01 {
        return None;
    }
    let lx = buf[1] as i32 - 128;
    let ly = buf[2] as i32 - 128;
    let ry = buf[4] as i32 - 128;
    let b0 = buf[8];
    let b1 = buf[9];

    let hat = b0 & 0x0F;
    let dpad_up = matches!(hat, 0 | 1 | 7);
    let dpad_right = matches!(hat, 1 | 2 | 3);
    let dpad_down = matches!(hat, 3 | 4 | 5);
    let dpad_left = matches!(hat, 5 | 6 | 7);

    let deadzone = 48;
    Some(RawPadSnapshot {
        up: dpad_up || ly < -deadzone,
        down: dpad_down || ly > deadzone,
        left: dpad_left || lx < -deadzone,
        right: dpad_right || lx > deadzone,
        action_x: (b0 & 0x10) != 0, // Square □
        confirm: (b0 & 0x20) != 0,  // Cross ✕
        back: (b0 & 0x40) != 0,     // Circle ○
        action_y: (b0 & 0x80) != 0, // Triangle △
        l1: (b1 & 0x01) != 0,
        r1: (b1 & 0x02) != 0,
        scroll_up: ry < -56,
        scroll_down: ry > 56,
    })
}

/// 边沿触发 + 长按连发 + 「先长按 R1 (≥200ms) 再按 L1」组合键状态机。
pub struct PadEdgeDecoder {
    prev: RawPadSnapshot,
    r1_pressed_at: Option<Instant>,
    combo_fired_this_r1: bool,
    dir_repeat_at: Option<Instant>,
    scroll_repeat_at: Option<Instant>,
}

impl PadEdgeDecoder {
    pub fn new() -> Self {
        Self {
            prev: RawPadSnapshot::default(),
            r1_pressed_at: None,
            combo_fired_this_r1: false,
            dir_repeat_at: None,
            scroll_repeat_at: None,
        }
    }

    pub fn update(&mut self, cur: RawPadSnapshot, now: Instant) -> (Vec<GamepadAction>, bool) {
        let mut actions = Vec::new();

        // 1. 专属呼出组合键：先长按 R1 (≥200ms) 再按 L1
        if cur.r1 && !self.prev.r1 {
            self.r1_pressed_at = Some(now);
            self.combo_fired_this_r1 = false;
        }

        let r1_held_ms = self
            .r1_pressed_at
            .map(|t| now.saturating_duration_since(t).as_millis())
            .unwrap_or(0);

        let l1_edge = cur.l1 && !self.prev.l1;
        if l1_edge {
            if cur.r1 && r1_held_ms >= 200 {
                if !self.combo_fired_this_r1 {
                    actions.push(GamepadAction::ToggleOverlay);
                    self.combo_fired_this_r1 = true;
                }
            } else if !cur.r1 {
                actions.push(GamepadAction::PrevTab);
            }
        }

        // R1 松开时：若未触发组合键且为短按（< 280ms），则作为普通 NextTab 使用
        if !cur.r1 && self.prev.r1 {
            if !self.combo_fired_this_r1 && r1_held_ms < 280 {
                actions.push(GamepadAction::NextTab);
            }
            self.r1_pressed_at = None;
            self.combo_fired_this_r1 = false;
        }

        // 2. 面板功能键（边沿触发）
        if cur.confirm && !self.prev.confirm {
            actions.push(GamepadAction::Confirm);
        }
        if cur.back && !self.prev.back {
            actions.push(GamepadAction::Back);
        }
        if cur.action_x && !self.prev.action_x {
            actions.push(GamepadAction::ActionX);
        }
        if cur.action_y && !self.prev.action_y {
            actions.push(GamepadAction::ActionY);
        }

        // 3. 方向键 / 左摇杆（首次立即触发，按住 300ms 后每 110ms 连发）
        let dir_now = if cur.up {
            Some(GamepadAction::Up)
        } else if cur.down {
            Some(GamepadAction::Down)
        } else if cur.left {
            Some(GamepadAction::Left)
        } else if cur.right {
            Some(GamepadAction::Right)
        } else {
            None
        };
        let dir_prev = if self.prev.up {
            Some(GamepadAction::Up)
        } else if self.prev.down {
            Some(GamepadAction::Down)
        } else if self.prev.left {
            Some(GamepadAction::Left)
        } else if self.prev.right {
            Some(GamepadAction::Right)
        } else {
            None
        };

        if let Some(d) = dir_now {
            if dir_prev != Some(d) {
                actions.push(d);
                self.dir_repeat_at = Some(now + Duration::from_millis(300));
            } else if self.dir_repeat_at.is_some_and(|t| now >= t) {
                actions.push(d);
                self.dir_repeat_at = Some(now + Duration::from_millis(110));
            }
        } else {
            self.dir_repeat_at = None;
        }

        // 4. 右摇杆连续滚动
        if cur.scroll_up || cur.scroll_down {
            if self.scroll_repeat_at.is_none_or(|t| now >= t) {
                actions.push(if cur.scroll_up {
                    GamepadAction::ScrollUp
                } else {
                    GamepadAction::ScrollDown
                });
                self.scroll_repeat_at = Some(now + Duration::from_millis(65));
            }
        } else {
            self.scroll_repeat_at = None;
        }

        let r1_ready = cur.r1 && r1_held_ms >= 200 && !self.combo_fired_this_r1;
        self.prev = cur;
        (actions, r1_ready)
    }
}

#[cfg(windows)]
fn win_gamepad_loop(shared: Arc<Mutex<GamepadShared>>) {
    use std::ffi::c_void;

    const SONY_VID: u16 = 0x054C;
    const DS5_PID: u16 = 0x0CE6;
    const DS5_EDGE_PID: u16 = 0x0DF2;

    const DIGCF_PRESENT: u32 = 0x0000_0002;
    const DIGCF_DEVICEINTERFACE: u32 = 0x0000_0010;
    const GENERIC_READ: u32 = 0x8000_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    const INVALID_HANDLE_VALUE: isize = -1;
    const ERROR_IO_PENDING: u32 = 997;
    const WAIT_OBJECT_0: u32 = 0;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct SpDeviceInterfaceData {
        cb_size: u32,
        interface_class_guid: Guid,
        flags: u32,
        reserved: usize,
    }

    #[repr(C)]
    struct HiddAttributes {
        size: u32,
        vendor_id: u16,
        product_id: u16,
        version_number: u16,
    }

    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        h_event: isize,
    }

    #[repr(C)]
    #[derive(Default)]
    struct XInputGamepad {
        w_buttons: u16,
        b_left_trigger: u8,
        b_right_trigger: u8,
        s_thumb_lx: i16,
        s_thumb_ly: i16,
        s_thumb_rx: i16,
        s_thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Default)]
    struct XInputState {
        dw_packet_number: u32,
        gamepad: XInputGamepad,
    }

    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

    #[link(name = "hid")]
    extern "system" {
        fn HidD_GetHidGuid(hid_guid: *mut Guid);
        fn HidD_GetAttributes(hid_device_object: isize, attributes: *mut HiddAttributes) -> i32;
    }

    #[link(name = "setupapi")]
    extern "system" {
        fn SetupDiGetClassDevsW(
            class_guid: *const Guid,
            enumerator: *const u16,
            hwnd_parent: isize,
            flags: u32,
        ) -> isize;
        fn SetupDiEnumDeviceInterfaces(
            dev_info_set: isize,
            dev_info_data: *const c_void,
            interface_class_guid: *const Guid,
            member_index: u32,
            device_interface_data: *mut SpDeviceInterfaceData,
        ) -> i32;
        fn SetupDiGetDeviceInterfaceDetailW(
            dev_info_set: isize,
            device_interface_data: *const SpDeviceInterfaceData,
            detail_data: *mut c_void,
            detail_data_size: u32,
            required_size: *mut u32,
            dev_info_data: *mut c_void,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(dev_info_set: isize) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            file_name: *const u16,
            desired_access: u32,
            share_mode: u32,
            security_attrs: *const c_void,
            creation_disposition: u32,
            flags_and_attrs: u32,
            template_file: isize,
        ) -> isize;
        fn ReadFile(
            file: isize,
            buffer: *mut u8,
            bytes_to_read: u32,
            bytes_read: *mut u32,
            overlapped: *mut Overlapped,
        ) -> i32;
        fn CreateEventW(
            attrs: *const c_void,
            manual_reset: i32,
            initial_state: i32,
            name: *const u16,
        ) -> isize;
        fn WaitForSingleObject(handle: isize, millis: u32) -> u32;
        fn GetOverlappedResult(
            file: isize,
            overlapped: *mut Overlapped,
            transferred: *mut u32,
            wait: i32,
        ) -> i32;
        fn CancelIo(file: isize) -> i32;
        fn CloseHandle(handle: isize) -> i32;
        fn GetLastError() -> u32;
        fn LoadLibraryW(lib_name: *const u16) -> isize;
        fn GetProcAddress(module: isize, proc_name: *const u8) -> *const c_void;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(vkey: i32) -> i16;
    }

    let load_xinput = || -> Option<XInputGetStateFn> {
        for dll in ["xinput1_4.dll", "xinput9_1_0.dll"] {
            let wide: Vec<u16> = dll.encode_utf16().chain(std::iter::once(0)).collect();
            let hmod = unsafe { LoadLibraryW(wide.as_ptr()) };
            if hmod != 0 {
                let proc = unsafe { GetProcAddress(hmod, b"XInputGetState\0".as_ptr()) };
                if !proc.is_null() {
                    return Some(unsafe { std::mem::transmute::<*const c_void, XInputGetStateFn>(proc) });
                }
            }
        }
        None
    };

    let open_wired_dualsense = || -> Option<isize> {
        unsafe {
            let mut guid = Guid::default();
            HidD_GetHidGuid(&mut guid);
            let dev_set = SetupDiGetClassDevsW(
                &guid,
                std::ptr::null(),
                0,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if dev_set == INVALID_HANDLE_VALUE || dev_set == 0 {
                return None;
            }
            let mut found = None;
            let mut idx = 0u32;
            loop {
                let mut if_data = SpDeviceInterfaceData {
                    cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
                    interface_class_guid: Guid::default(),
                    flags: 0,
                    reserved: 0,
                };
                if SetupDiEnumDeviceInterfaces(dev_set, std::ptr::null(), &guid, idx, &mut if_data) == 0 {
                    break;
                }
                idx += 1;

                let mut req_size = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    dev_set,
                    &if_data,
                    std::ptr::null_mut(),
                    0,
                    &mut req_size,
                    std::ptr::null_mut(),
                );
                if req_size < 8 || req_size > 4096 {
                    continue;
                }
                let mut detail_buf = vec![0u8; req_size as usize];
                // SP_DEVICE_INTERFACE_DETAIL_DATA_W.cbSize 在 x64 Windows 为 8
                let cb_detail: u32 = if std::mem::size_of::<usize>() == 8 { 8 } else { 6 };
                detail_buf[0..4].copy_from_slice(&cb_detail.to_le_bytes());

                if SetupDiGetDeviceInterfaceDetailW(
                    dev_set,
                    &if_data,
                    detail_buf.as_mut_ptr() as *mut c_void,
                    req_size,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                ) == 0
                {
                    continue;
                }

                let path_ptr = detail_buf.as_ptr().add(4) as *const u16;
                let handle = CreateFileW(
                    path_ptr,
                    GENERIC_READ,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    0,
                );
                if handle == INVALID_HANDLE_VALUE || handle == 0 {
                    continue;
                }

                let mut attrs = HiddAttributes {
                    size: std::mem::size_of::<HiddAttributes>() as u32,
                    vendor_id: 0,
                    product_id: 0,
                    version_number: 0,
                };
                if HidD_GetAttributes(handle, &mut attrs) != 0
                    && attrs.vendor_id == SONY_VID
                    && (attrs.product_id == DS5_PID || attrs.product_id == DS5_EDGE_PID)
                {
                    found = Some(handle);
                    break;
                }
                CloseHandle(handle);
            }
            SetupDiDestroyDeviceInfoList(dev_set);
            found
        }
    };

    let xinput_fn = load_xinput();
    let mut ds5_handle: Option<isize> = None;
    let ds5_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    let mut last_ds5_scan = Instant::now() - Duration::from_secs(5);
    let mut decoder = PadEdgeDecoder::new();
    let mut last_ds5_snap = RawPadSnapshot::default();
    let mut prev_alt_i = false;

    loop {
        let now = Instant::now();

        // 0. 键盘备用全局快捷键 Alt + I（防抖边沿触发）
        let alt_down = unsafe { (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0 };
        let i_down = unsafe { (GetAsyncKeyState(0x49) as u16 & 0x8000) != 0 };
        let alt_i = alt_down && i_down;
        if alt_i && !prev_alt_i {
            if let Ok(mut g) = shared.lock() {
                g.queue.push_back(GamepadAction::ToggleOverlay);
            }
        }
        prev_alt_i = alt_i;

        // 1. 优先尝试有线 DualSense (DS5) 原生 USB HID
        if ds5_handle.is_none() && now.duration_since(last_ds5_scan) >= Duration::from_millis(1500) {
            last_ds5_scan = now;
            ds5_handle = open_wired_dualsense();
        }

        let mut active_kind: Option<GamepadKind> = None;
        let mut active_snap: Option<RawPadSnapshot> = None;

        if let Some(h) = ds5_handle {
            let mut buf = [0u8; 78];
            let mut ov = Overlapped {
                internal: 0,
                internal_high: 0,
                offset: 0,
                offset_high: 0,
                h_event: ds5_event,
            };
            let mut read_bytes = 0u32;
            let ok = unsafe {
                ReadFile(
                    h,
                    buf.as_mut_ptr(),
                    64,
                    &mut read_bytes,
                    &mut ov,
                )
            };
            let mut got_report = false;
            let mut disconnected = false;
            if ok != 0 {
                got_report = read_bytes >= 11;
            } else {
                let err = unsafe { GetLastError() };
                if err == ERROR_IO_PENDING {
                    let wait = unsafe { WaitForSingleObject(ds5_event, 14) };
                    if wait == WAIT_OBJECT_0 {
                        let mut xfer = 0u32;
                        if unsafe { GetOverlappedResult(h, &mut ov, &mut xfer, 0) } != 0 {
                            got_report = xfer >= 11;
                        } else {
                            disconnected = true;
                        }
                    } else {
                        unsafe {
                            CancelIo(h);
                        }
                        // 超时无新报告但设备仍在线，沿用上一帧快照维持长按计时
                        active_kind = Some(GamepadKind::DualSenseWired);
                        active_snap = Some(last_ds5_snap);
                    }
                } else {
                    disconnected = true;
                }
            }

            if disconnected {
                unsafe {
                    CloseHandle(h);
                }
                ds5_handle = None;
                last_ds5_snap = RawPadSnapshot::default();
            } else if got_report {
                if let Some(snap) = parse_dualsense_usb_report(&buf) {
                    last_ds5_snap = snap;
                    active_kind = Some(GamepadKind::DualSenseWired);
                    active_snap = Some(snap);
                } else {
                    active_kind = Some(GamepadKind::DualSenseWired);
                    active_snap = Some(last_ds5_snap);
                }
            }
        }

        // 2. 若未连接有线 DS5，则回退 XInput（避免同一手柄开 Steam Input 时重复触发！）
        if active_kind.is_none() {
            if let Some(get_state) = xinput_fn {
                for slot in 0..4u32 {
                    let mut st = XInputState::default();
                    let res = unsafe { get_state(slot, &mut st) };
                    if res == 0 {
                        let b = st.gamepad.w_buttons;
                        let dz = 11_000i16;
                        let snap = RawPadSnapshot {
                            up: (b & 0x0001) != 0 || st.gamepad.s_thumb_ly > dz,
                            down: (b & 0x0002) != 0 || st.gamepad.s_thumb_ly < -dz,
                            left: (b & 0x0004) != 0 || st.gamepad.s_thumb_lx < -dz,
                            right: (b & 0x0008) != 0 || st.gamepad.s_thumb_lx > dz,
                            l1: (b & 0x0100) != 0,
                            r1: (b & 0x0200) != 0,
                            confirm: (b & 0x1000) != 0,
                            back: (b & 0x2000) != 0,
                            action_x: (b & 0x4000) != 0,
                            action_y: (b & 0x8000) != 0,
                            scroll_up: st.gamepad.s_thumb_ry > 14_000,
                            scroll_down: st.gamepad.s_thumb_ry < -14_000,
                        };
                        active_kind = Some(GamepadKind::XInput);
                        active_snap = Some(snap);
                        break;
                    }
                }
            }
        }

        if let Some(snap) = active_snap {
            let (actions, r1_ready) = decoder.update(snap, now);
            if let Ok(mut g) = shared.lock() {
                g.connected = active_kind;
                g.r1_holding = r1_ready;
                for a in actions {
                    if g.queue.len() < 32 {
                        g.queue.push_back(a);
                    }
                }
            }
        } else if let Ok(mut g) = shared.lock() {
            g.connected = None;
            g.r1_holding = false;
        }

        std::thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dualsense_usb_report_buttons_and_dpad() {
        let mut buf = [0u8; 64];
        buf[0] = 0x01; // USB report ID
        buf[1] = 0x80;
        buf[2] = 0x80;
        buf[3] = 0x80;
        buf[4] = 0x80;
        buf[8] = 0x20 | 0x00; // Cross (0x20) + D-pad North (0x00)
        buf[9] = 0x02 | 0x01; // R1 (0x02) + L1 (0x01)
        let snap = parse_dualsense_usb_report(&buf).unwrap();
        assert!(snap.confirm);
        assert!(snap.up);
        assert!(snap.r1);
        assert!(snap.l1);
        assert!(!snap.back);
    }

    #[test]
    fn hold_r1_then_press_l1_triggers_toggle_overlay_without_spurious_tab_switch() {
        let mut dec = PadEdgeDecoder::new();
        let t0 = Instant::now();
        // 1. 按下 R1
        let mut s = RawPadSnapshot {
            r1: true,
            ..Default::default()
        };
        let (a1, ready1) = dec.update(s, t0);
        assert!(a1.is_empty());
        assert!(!ready1);

        // 2. 长按 R1 满 240ms，再按下 L1 -> 精准触发 ToggleOverlay
        s.l1 = true;
        let (a2, _) = dec.update(s, t0 + Duration::from_millis(240));
        assert_eq!(a2, vec![GamepadAction::ToggleOverlay]);

        // 3. 松开 R1 与 L1 -> 不应误触发 NextTab / PrevTab
        let (a3, _) = dec.update(RawPadSnapshot::default(), t0 + Duration::from_millis(320));
        assert!(a3.is_empty());
    }
}
