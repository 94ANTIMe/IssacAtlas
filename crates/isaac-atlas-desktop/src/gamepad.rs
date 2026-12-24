//! 原生 Windows 双引擎手柄驱动：有线 DualSense (PS5 / DS5 USB HID) + XInput，外加全局键盘热键 Alt+I。
//!
//! - 零额外第三方 Crate 依赖，纯 Win32 系统 DLL（`setupapi.dll` / `hid.dll` / `xinput1_4.dll` / `user32.dll`）。
//! - 有线 DS5 以 `FILE_SHARE_READ | FILE_SHARE_WRITE` 共享只读打开，通过 `HidP_GetCaps` 精确匹配
//!   `UsagePage == 0x01 && Usage == 0x05`（Generic Desktop / Gamepad）且 `InputReportByteLength >= 64` 的接口，
//!   不与音频/触控等辅助 HID 接口混淆，也不与游戏本体或 Steam Input 抢占设备。
//! - Overlapped HID 异步读取使用长生命周期堆分配缓冲区，并在 `CancelIo` 后强制阻塞等待
//!   `GetOverlappedResult(..., TRUE)` 完成 IRP 清理，杜绝栈/堆 UAF 崩溃。
//! - 焦点门控 + 无锁空闲检测：后台无焦点或禁用时以 250ms 深度休眠，UI 空闲轮询零互斥锁开销。
//! - 专属呼出组合键：**先长按 R1 (≥200ms) 再按 L1**（兼容 XInput 的先长按 RB 再按 LB；键盘备用 `Alt+I`）。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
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

/// 语义事件类型别名（与 `GamepadAction` 完全等价，方便新旧调用方统一使用）。
pub type GamepadEvent = GamepadAction;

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

    fn to_atomic_u8(kind: Option<Self>) -> u8 {
        match kind {
            None => 0,
            Some(GamepadKind::DualSenseWired) => 1,
            Some(GamepadKind::XInput) => 2,
        }
    }

    fn from_atomic_u8(val: u8) -> Option<Self> {
        match val {
            1 => Some(GamepadKind::DualSenseWired),
            2 => Some(GamepadKind::XInput),
            _ => None,
        }
    }
}

struct GamepadShared {
    enabled: AtomicBool,
    window_focused: AtomicBool,
    connected_kind: AtomicU8,
    r1_holding: AtomicBool,
    pending_events: AtomicBool,
    queue: Mutex<VecDeque<GamepadAction>>,
}

impl Default for GamepadShared {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            window_focused: AtomicBool::new(true),
            connected_kind: AtomicU8::new(0),
            r1_holding: AtomicBool::new(false),
            pending_events: AtomicBool::new(false),
            queue: Mutex::new(VecDeque::new()),
        }
    }
}

impl GamepadShared {
    #[cfg(any(windows, test))]
    fn push_event(&self, event: GamepadAction) {
        if let Ok(mut q) = self.queue.lock() {
            if q.len() < 32 {
                q.push_back(event);
                self.pending_events.store(true, Ordering::Release);
            }
        }
    }

    #[cfg(windows)]
    fn push_events(&self, events: &[GamepadAction]) {
        if events.is_empty() {
            return;
        }
        if let Ok(mut q) = self.queue.lock() {
            for &a in events {
                if q.len() < 32 {
                    q.push_back(a);
                }
            }
            if !q.is_empty() {
                self.pending_events.store(true, Ordering::Release);
            }
        }
    }
}

/// 线程安全的手柄服务句柄，由桌面端主视图轮询消费动作。
#[derive(Clone)]
pub struct GamepadService {
    shared: Arc<GamepadShared>,
}

impl GamepadService {
    pub fn start() -> Self {
        let shared = Arc::new(GamepadShared::default());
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

    /// 启用或暂停手柄监听（禁用时后台线程进入 250ms 深度休眠）。
    pub fn set_enabled(&self, enabled: bool) {
        self.shared.enabled.store(enabled, Ordering::Release);
        if !enabled {
            self.shared.r1_holding.store(false, Ordering::Release);
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.shared.enabled.load(Ordering::Acquire)
    }

    /// 通知后台线程当前窗口/覆层是否处于焦点状态（失焦时 250ms 休眠，零 HID/XInput 轮询开销）。
    pub fn set_window_focused(&self, focused: bool) {
        self.shared.window_focused.store(focused, Ordering::Release);
        if !focused {
            self.shared.r1_holding.store(false, Ordering::Release);
        }
    }

    pub fn is_window_focused(&self) -> bool {
        self.shared.window_focused.load(Ordering::Acquire)
    }

    /// 无锁快速检查当前是否有待消费的手柄事件（空闲时 UI 无需获取任何 Mutex）。
    pub fn has_pending_events(&self) -> bool {
        self.shared.pending_events.load(Ordering::Acquire)
    }

    /// 无锁读取当前已连接的手柄类型。
    pub fn connected_kind(&self) -> Option<GamepadKind> {
        GamepadKind::from_atomic_u8(self.shared.connected_kind.load(Ordering::Acquire))
    }

    /// 无锁读取是否处于「长按 R1 已就绪」状态。
    pub fn is_r1_holding(&self) -> bool {
        self.shared.r1_holding.load(Ordering::Acquire)
    }

    /// 无锁一次性读取手柄状态：`(connected_kind, r1_holding)`。
    pub fn status(&self) -> (Option<GamepadKind>, bool) {
        (self.connected_kind(), self.is_r1_holding())
    }

    /// 消费所有待处理手柄事件（无事件时零锁快速返回空向量）。
    pub fn poll_events(&self) -> Vec<GamepadEvent> {
        if !self.has_pending_events() {
            return Vec::new();
        }
        let Ok(mut guard) = self.shared.queue.lock() else {
            return Vec::new();
        };
        let events: Vec<GamepadEvent> = guard.drain(..).collect();
        self.shared.pending_events.store(false, Ordering::Release);
        events
    }

    /// 兼容旧名：`poll_events()` 别名。
    pub fn drain_events(&self) -> Vec<GamepadEvent> {
        self.poll_events()
    }

    /// 兼容桌面端现有调用：`poll_events()` 别名。
    pub fn drain_actions(&self) -> Vec<GamepadAction> {
        self.poll_events()
    }
}

/// 校验 HID `HIDP_CAPS` 是否为标准 DualSense 游戏手柄接口（Generic Desktop / Gamepad，输入报告 ≥ 64 字节）。
pub fn is_dualsense_gamepad_caps(
    usage_page: u16,
    usage: u16,
    input_report_byte_length: u16,
) -> bool {
    const HID_USAGE_PAGE_GENERIC_DESKTOP: u16 = 0x0001;
    const HID_USAGE_GENERIC_GAMEPAD: u16 = 0x0005;
    usage_page == HID_USAGE_PAGE_GENERIC_DESKTOP
        && usage == HID_USAGE_GENERIC_GAMEPAD
        && input_report_byte_length >= 64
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

    pub fn reset(&mut self) {
        self.prev = RawPadSnapshot::default();
        self.r1_pressed_at = None;
        self.combo_fired_this_r1 = false;
        self.dir_repeat_at = None;
        self.scroll_repeat_at = None;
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
#[repr(C)]
#[derive(Default)]
struct HidpCaps {
    usage: u16,
    usage_page: u16,
    input_report_byte_length: u16,
    output_report_byte_length: u16,
    feature_report_byte_length: u16,
    reserved: [u16; 17],
    number_link_collection_nodes: u16,
    number_input_button_caps: u16,
    number_input_value_caps: u16,
    number_input_data_indices: u16,
    number_output_button_caps: u16,
    number_output_value_caps: u16,
    number_output_data_indices: u16,
    number_feature_button_caps: u16,
    number_feature_value_caps: u16,
    number_feature_data_indices: u16,
}

#[cfg(windows)]
fn win_gamepad_loop(shared: Arc<GamepadShared>) {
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
    const ERROR_OPERATION_ABORTED: u32 = 995;
    const ERROR_IO_PENDING: u32 = 997;
    const WAIT_OBJECT_0: u32 = 0;
    const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;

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
        fn HidD_GetAttributes(hid_device_object: isize, attributes: *mut HiddAttributes) -> u8;
        fn HidD_GetPreparsedData(
            hid_device_object: isize,
            preparsed_data: *mut *mut c_void,
        ) -> u8;
        fn HidD_FreePreparsedData(preparsed_data: *mut c_void) -> u8;
        fn HidP_GetCaps(preparsed_data: *mut c_void, capabilities: *mut HidpCaps) -> i32;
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
        fn ResetEvent(h_event: isize) -> i32;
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
                    return Some(unsafe {
                        std::mem::transmute::<*const c_void, XInputGetStateFn>(proc)
                    });
                }
            }
        }
        None
    };

    let open_wired_dualsense = || -> Option<(isize, u32)> {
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
                if SetupDiEnumDeviceInterfaces(
                    dev_set,
                    std::ptr::null(),
                    &guid,
                    idx,
                    &mut if_data,
                ) == 0
                {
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
                let cb_detail: u32 = if std::mem::size_of::<usize>() == 8 {
                    8
                } else {
                    6
                };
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
                let vid_pid_match = HidD_GetAttributes(handle, &mut attrs) != 0
                    && attrs.vendor_id == SONY_VID
                    && (attrs.product_id == DS5_PID || attrs.product_id == DS5_EDGE_PID);

                if vid_pid_match {
                    let mut preparsed: *mut c_void = std::ptr::null_mut();
                    if HidD_GetPreparsedData(handle, &mut preparsed) != 0 && !preparsed.is_null() {
                        let mut caps = HidpCaps::default();
                        let status = HidP_GetCaps(preparsed, &mut caps);
                        HidD_FreePreparsedData(preparsed);

                        if status == HIDP_STATUS_SUCCESS
                            && is_dualsense_gamepad_caps(
                                caps.usage_page,
                                caps.usage,
                                caps.input_report_byte_length,
                            )
                        {
                            let report_len = (caps.input_report_byte_length as u32).clamp(64, 78);
                            found = Some((handle, report_len));
                            break;
                        }
                    }
                }
                CloseHandle(handle);
            }
            SetupDiDestroyDeviceInfoList(dev_set);
            found
        }
    };

    let xinput_fn = load_xinput();
    let mut ds5_handle: Option<(isize, u32)> = None;
    let ds5_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    let ds5_event_valid = ds5_event != 0 && ds5_event != INVALID_HANDLE_VALUE;

    // 长生命周期堆分配 Overlapped 与读缓冲区，确保在整个异步 IRP 生命周期内地址稳定、永不失效。
    let mut ds5_buf: Box<[u8; 78]> = Box::new([0u8; 78]);
    let mut ds5_ov: Box<Overlapped> = Box::new(Overlapped {
        internal: 0,
        internal_high: 0,
        offset: 0,
        offset_high: 0,
        h_event: ds5_event,
    });

    let mut last_reconnect_scan = Instant::now() - Duration::from_secs(5);
    let mut last_xinput_slot: Option<u32> = None;
    let mut decoder = PadEdgeDecoder::new();
    let mut last_ds5_snap = RawPadSnapshot::default();
    let mut prev_alt_i = false;
    let mut was_sleeping = false;

    loop {
        // 0. 焦点门控与开关门控：失焦或禁用时以 250ms 深度休眠，不做任何 HID/XInput 轮询
        let active_allowed =
            shared.enabled.load(Ordering::Acquire) && shared.window_focused.load(Ordering::Acquire);
        if !active_allowed {
            if !was_sleeping {
                decoder.reset();
                prev_alt_i = false;
                shared.r1_holding.store(false, Ordering::Release);
                was_sleeping = true;
            }
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        was_sleeping = false;

        let now = Instant::now();

        // 1. 键盘备用全局快捷键 Alt + I（防抖边沿触发）
        let alt_down = unsafe { (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0 };
        let i_down = unsafe { (GetAsyncKeyState(0x49) as u16 & 0x8000) != 0 };
        let alt_i = alt_down && i_down;
        if alt_i && !prev_alt_i {
            shared.push_event(GamepadAction::ToggleOverlay);
        }
        prev_alt_i = alt_i;

        // 2. 断连状态下每 2.0 秒才重新枚举设备，避免高频扫描
        let reconnect_due = now.duration_since(last_reconnect_scan) >= Duration::from_secs(2);
        if ds5_handle.is_none() && ds5_event_valid && reconnect_due {
            last_reconnect_scan = now;
            ds5_handle = open_wired_dualsense();
        }

        let mut active_kind: Option<GamepadKind> = None;
        let mut active_snap: Option<RawPadSnapshot> = None;

        // 3. 优先读取有线 DualSense (DS5) 原生 USB HID
        if let Some((h, report_len)) = ds5_handle {
            ds5_buf.fill(0);
            *ds5_ov = Overlapped {
                internal: 0,
                internal_high: 0,
                offset: 0,
                offset_high: 0,
                h_event: ds5_event,
            };
            unsafe {
                ResetEvent(ds5_event);
            }

            let mut read_bytes = 0u32;
            let ok = unsafe {
                ReadFile(
                    h,
                    ds5_buf.as_mut_ptr(),
                    report_len,
                    &mut read_bytes,
                    ds5_ov.as_mut(),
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
                        if unsafe { GetOverlappedResult(h, ds5_ov.as_mut(), &mut xfer, 0) } != 0 {
                            got_report = xfer >= 11;
                        } else {
                            disconnected = true;
                        }
                    } else {
                        // 超时：发起 CancelIo 并强制阻塞等待 IRP 彻底完成/取消后再继续使用缓冲区
                        unsafe {
                            CancelIo(h);
                        }
                        let mut xfer = 0u32;
                        let cancel_res =
                            unsafe { GetOverlappedResult(h, ds5_ov.as_mut(), &mut xfer, 1) };
                        if cancel_res != 0 {
                            // 极少数竞态：在 CancelIo 生效前内核恰好完成了读取
                            got_report = xfer >= 11;
                        } else {
                            let cancel_err = unsafe { GetLastError() };
                            if cancel_err == ERROR_OPERATION_ABORTED {
                                // 正常取消超时：设备仍在线，沿用上一帧快照维持长按计时
                                active_kind = Some(GamepadKind::DualSenseWired);
                                active_snap = Some(last_ds5_snap);
                            } else {
                                disconnected = true;
                            }
                        }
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
                last_reconnect_scan = now;
            } else if got_report {
                if let Some(snap) = parse_dualsense_usb_report(&ds5_buf[..report_len as usize]) {
                    last_ds5_snap = snap;
                    active_kind = Some(GamepadKind::DualSenseWired);
                    active_snap = Some(snap);
                } else {
                    active_kind = Some(GamepadKind::DualSenseWired);
                    active_snap = Some(last_ds5_snap);
                }
            }
        }

        // 4. 若未连接有线 DS5，则回退 XInput（仅当已连接槽位或到了 2.0s 重连检测窗口时扫描）
        if active_kind.is_none() {
            if let Some(get_state) = xinput_fn {
                let try_slot = |slot: u32| -> Option<RawPadSnapshot> {
                    let mut st = XInputState::default();
                    let res = unsafe { get_state(slot, &mut st) };
                    if res == 0 {
                        let b = st.gamepad.w_buttons;
                        let dz = 11_000i16;
                        Some(RawPadSnapshot {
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
                        })
                    } else {
                        None
                    }
                };

                if let Some(slot) = last_xinput_slot {
                    if let Some(snap) = try_slot(slot) {
                        active_kind = Some(GamepadKind::XInput);
                        active_snap = Some(snap);
                    } else {
                        last_xinput_slot = None;
                        last_reconnect_scan = now;
                    }
                } else if reconnect_due {
                    last_reconnect_scan = now;
                    for slot in 0..4u32 {
                        if let Some(snap) = try_slot(slot) {
                            last_xinput_slot = Some(slot);
                            active_kind = Some(GamepadKind::XInput);
                            active_snap = Some(snap);
                            break;
                        }
                    }
                }
            }
        } else {
            last_xinput_slot = None;
        }

        if let Some(snap) = active_snap {
            let (actions, r1_ready) = decoder.update(snap, now);
            shared
                .connected_kind
                .store(GamepadKind::to_atomic_u8(active_kind), Ordering::Release);
            shared.r1_holding.store(r1_ready, Ordering::Release);
            shared.push_events(&actions);

            // 已连接状态：DS5 的 WaitForSingleObject 已消耗 ~14ms，附加 10ms 达成 ~40Hz；XInput 20ms 达成 ~50Hz
            let sleep_ms = if active_kind == Some(GamepadKind::DualSenseWired) {
                10
            } else {
                20
            };
            std::thread::sleep(Duration::from_millis(sleep_ms));
        } else {
            shared.connected_kind.store(0, Ordering::Release);
            shared.r1_holding.store(false, Ordering::Release);
            decoder.reset();
            // 聚焦但未连接手柄：100ms 低功耗间隔（重连扫描严格按 2.0s 节流，同时保持 Alt+I 快捷响应）
            std::thread::sleep(Duration::from_millis(100));
        }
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

    #[test]
    fn dualsense_hid_caps_filter_accepts_only_gamepad_interface() {
        assert!(is_dualsense_gamepad_caps(0x01, 0x05, 64));
        assert!(is_dualsense_gamepad_caps(0x01, 0x05, 78));
        // Reject audio / vendor / consumer / short-report interfaces
        assert!(!is_dualsense_gamepad_caps(0x0C, 0x01, 64));
        assert!(!is_dualsense_gamepad_caps(0x01, 0x04, 64));
        assert!(!is_dualsense_gamepad_caps(0x01, 0x05, 32));
        #[cfg(windows)]
        assert_eq!(std::mem::size_of::<HidpCaps>(), 64);
    }

    #[test]
    fn gamepad_service_focus_gate_and_lock_free_event_drain() {
        let shared = Arc::new(GamepadShared::default());
        let svc = GamepadService {
            shared: shared.clone(),
        };
        assert!(svc.is_enabled());
        assert!(svc.is_window_focused());
        assert!(!svc.has_pending_events());
        assert!(svc.poll_events().is_empty());
        assert_eq!(svc.status(), (None, false));

        shared.push_event(GamepadAction::Confirm);
        shared.push_event(GamepadAction::NextTab);
        assert!(svc.has_pending_events());
        assert_eq!(
            svc.poll_events(),
            vec![GamepadAction::Confirm, GamepadAction::NextTab]
        );
        assert!(!svc.has_pending_events());
        assert!(svc.drain_events().is_empty());
        assert!(svc.drain_actions().is_empty());

        svc.set_window_focused(false);
        assert!(!svc.is_window_focused());
        svc.set_enabled(false);
        assert!(!svc.is_enabled());
    }
}
