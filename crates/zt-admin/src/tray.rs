//! Windows system tray icon for ZoneTrading Admin and ZoneTrading Connector.
//! Allows hiding the window to the tray while Core and tunnels keep running,
//! restoring on click, and quitting cleanly from the tray context menu.

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    Quit,
}

// SAFETY: Win32 FFI for the Windows system tray icon (Shell_NotifyIconW, hidden
// message window, and EnumWindows to hide/restore the main window).
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod win {
    use super::TrayEvent;
    use makepad_widgets::SignalToUI;
    use std::ffi::c_void;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    };

    type Hwnd = isize;
    type Hinstance = isize;
    type Hicon = isize;
    type Hmenu = isize;
    type Hbrush = isize;
    type Hcursor = isize;
    type Wparam = usize;
    type Lparam = isize;
    type Lresult = isize;

    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_COMMAND: u32 = 0x0111;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const WM_APP: u32 = 0x8000;
    const WM_TRAY: u32 = WM_APP + 1;
    const WM_UPDATE_LABELS: u32 = WM_APP + 2;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_MODIFY: u32 = 0x0000_0001;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const MF_STRING: u32 = 0x0000_0000;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_BOTTOMALIGN: u32 = 0x0020;

    const ID_OPEN: usize = 1001;
    const ID_QUIT: usize = 1002;
    const ICON_UID: u32 = 1;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: Wparam,
        lparam: Lparam,
        time: u32,
        pt: Point,
        lprivate: u32,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: Hinstance,
        h_icon: Hicon,
        h_cursor: Hcursor,
        hbr_background: Hbrush,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        hwnd: Hwnd,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: Hicon,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_timeout_or_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: [u8; 16],
        h_balloon_icon: Hicon,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
        fn GetCurrentProcessId() -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            hwnd_parent: Hwnd,
            h_menu: Hmenu,
            h_instance: Hinstance,
            lp_param: *mut c_void,
        ) -> Hwnd;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
        fn GetMessageW(
            lp_msg: *mut Msg,
            hwnd: Hwnd,
            msg_filter_min: u32,
            msg_filter_max: u32,
        ) -> i32;
        fn TranslateMessage(lp_msg: *const Msg) -> i32;
        fn DispatchMessageW(lp_msg: *const Msg) -> Lresult;
        fn PostQuitMessage(n_exit_code: i32);
        fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> i32;
        fn LoadIconW(h_instance: Hinstance, lp_icon_name: *const u16) -> Hicon;
        fn CreatePopupMenu() -> Hmenu;
        fn AppendMenuW(
            h_menu: Hmenu,
            u_flags: u32,
            u_id_new_item: usize,
            lp_new_item: *const u16,
        ) -> i32;
        fn DestroyMenu(h_menu: Hmenu) -> i32;
        fn TrackPopupMenu(
            h_menu: Hmenu,
            u_flags: u32,
            x: i32,
            y: i32,
            n_reserved: i32,
            hwnd: Hwnd,
            prc_rect: *const c_void,
        ) -> i32;
        fn GetCursorPos(lp_point: *mut Point) -> i32;
        fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> i32;
        fn IsWindow(hwnd: Hwnd) -> i32;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
        fn EnumWindows(
            lp_enum_func: unsafe extern "system" fn(Hwnd, Lparam) -> i32,
            lparam: Lparam,
        ) -> i32;
        fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(dw_message: u32, lp_data: *mut NotifyIconDataW) -> i32;
    }

    const GWLP_USERDATA: i32 = -21;

    struct Labels {
        tip: String,
        open: String,
        quit: String,
    }

    struct Shared {
        tx: mpsc::Sender<TrayEvent>,
        main_hwnd: AtomicUsize,
        tray_hwnd: AtomicUsize,
        labels: Mutex<Labels>,
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn fill_tip(dst: &mut [u16; 128], text: &str) {
        dst.fill(0);
        for (slot, unit) in dst.iter_mut().take(127).zip(text.encode_utf16()) {
            *slot = unit;
        }
    }

    fn load_app_icon() -> Hicon {
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let icon = LoadIconW(module, std::ptr::without_provenance::<u16>(1));
            if icon != 0 {
                return icon;
            }
            // IDI_APPLICATION = 32512
            LoadIconW(0, std::ptr::without_provenance::<u16>(32512))
        }
    }

    fn find_main_window(exclude: Hwnd) -> Option<Hwnd> {
        struct Search {
            pid: u32,
            exclude: Hwnd,
            found: Hwnd,
        }
        unsafe extern "system" fn visit(hwnd: Hwnd, lparam: Lparam) -> i32 {
            let search = &mut *(lparam as *mut Search);
            if hwnd == search.exclude || IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == search.pid && GetWindowTextLengthW(hwnd) > 0 {
                search.found = hwnd;
                return 0;
            }
            1
        }
        let mut search = Search {
            pid: unsafe { GetCurrentProcessId() },
            exclude,
            found: 0,
        };
        unsafe {
            EnumWindows(visit, (&mut search as *mut Search) as Lparam);
        }
        (search.found != 0).then_some(search.found)
    }

    fn restore_hwnd(hwnd: Hwnd) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            if IsWindow(hwnd) != 0 {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }

    fn notify_data(hwnd: Hwnd, icon: Hicon, tip: &str) -> NotifyIconDataW {
        let mut data: NotifyIconDataW = unsafe { std::mem::zeroed() };
        data.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
        data.hwnd = hwnd;
        data.u_id = ICON_UID;
        data.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.u_callback_message = WM_TRAY;
        data.h_icon = icon;
        fill_tip(&mut data.sz_tip, tip);
        data
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: Hwnd,
        msg: u32,
        wparam: Wparam,
        lparam: Lparam,
    ) -> Lresult {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Shared;
        match msg {
            WM_TRAY => {
                let kind = (lparam as u32) & 0xFFFF;
                if matches!(kind, WM_LBUTTONUP | WM_LBUTTONDBLCLK) {
                    if !ptr.is_null() {
                        let shared = &*ptr;
                        restore_hwnd(shared.main_hwnd.load(Ordering::Relaxed) as Hwnd);
                        let _ = shared.tx.send(TrayEvent::Show);
                        SignalToUI::set_ui_signal();
                    }
                    return 0;
                }
                if matches!(kind, WM_RBUTTONUP | WM_CONTEXTMENU) {
                    if !ptr.is_null() {
                        let shared = &*ptr;
                        let (open_text, quit_text) = {
                            let guard = shared
                                .labels
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            (guard.open.clone(), guard.quit.clone())
                        };
                        let menu = CreatePopupMenu();
                        if menu != 0 {
                            let open_w = wide(&open_text);
                            let quit_w = wide(&quit_text);
                            AppendMenuW(menu, MF_STRING, ID_OPEN, open_w.as_ptr());
                            AppendMenuW(menu, MF_STRING, ID_QUIT, quit_w.as_ptr());
                            let mut pt = Point { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            TrackPopupMenu(
                                menu,
                                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                std::ptr::null(),
                            );
                            DestroyMenu(menu);
                        }
                    }
                    return 0;
                }
            }
            WM_COMMAND => {
                let id = wparam & 0xFFFF;
                if !ptr.is_null() {
                    let shared = &*ptr;
                    match id {
                        ID_OPEN => {
                            restore_hwnd(shared.main_hwnd.load(Ordering::Relaxed) as Hwnd);
                            let _ = shared.tx.send(TrayEvent::Show);
                            SignalToUI::set_ui_signal();
                        }
                        ID_QUIT => {
                            let _ = shared.tx.send(TrayEvent::Quit);
                            SignalToUI::set_ui_signal();
                        }
                        _ => {}
                    }
                }
                return 0;
            }
            WM_UPDATE_LABELS => {
                if !ptr.is_null() {
                    let shared = &*ptr;
                    let tip = shared
                        .labels
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .tip
                        .clone();
                    let mut data = notify_data(hwnd, load_app_icon(), &tip);
                    Shell_NotifyIconW(NIM_MODIFY, &mut data);
                }
                return 0;
            }
            WM_CLOSE => {
                let mut data: NotifyIconDataW = std::mem::zeroed();
                data.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
                data.hwnd = hwnd;
                data.u_id = ICON_UID;
                Shell_NotifyIconW(NIM_DELETE, &mut data);
                DestroyWindow(hwnd);
                return 0;
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub struct Tray {
        shared: Arc<Shared>,
        rx: mpsc::Receiver<TrayEvent>,
    }

    impl Default for Tray {
        fn default() -> Self {
            Self::new("ZoneTrading", "Open", "Quit")
        }
    }

    impl Tray {
        pub fn new(tip: &str, open: &str, quit: &str) -> Self {
            let (tx, rx) = mpsc::channel();
            let shared = Arc::new(Shared {
                tx,
                main_hwnd: AtomicUsize::new(0),
                tray_hwnd: AtomicUsize::new(0),
                labels: Mutex::new(Labels {
                    tip: tip.to_string(),
                    open: open.to_string(),
                    quit: quit.to_string(),
                }),
            });
            let worker = Arc::clone(&shared);
            let _ = std::thread::Builder::new()
                .name("zt-tray".into())
                .spawn(move || run_tray(worker));
            Self { shared, rx }
        }

        pub fn set_labels(&self, tip: &str, open: &str, quit: &str) {
            if let Ok(mut guard) = self.shared.labels.lock() {
                if guard.tip == tip && guard.open == open && guard.quit == quit {
                    return;
                }
                guard.tip = tip.to_string();
                guard.open = open.to_string();
                guard.quit = quit.to_string();
            }
            let hwnd = self.shared.tray_hwnd.load(Ordering::Relaxed) as Hwnd;
            if hwnd != 0 {
                unsafe {
                    PostMessageW(hwnd, WM_UPDATE_LABELS, 0, 0);
                }
            }
        }

        pub fn hide_to_tray(&self) -> bool {
            let exclude = self.shared.tray_hwnd.load(Ordering::Relaxed) as Hwnd;
            let mut hwnd = self.shared.main_hwnd.load(Ordering::Relaxed) as Hwnd;
            if hwnd == 0 || unsafe { IsWindow(hwnd) == 0 } {
                if let Some(found) = find_main_window(exclude) {
                    hwnd = found;
                    self.shared
                        .main_hwnd
                        .store(hwnd as usize, Ordering::Relaxed);
                }
            }
            if hwnd == 0 {
                return false;
            }
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
            true
        }

        pub fn show_window(&self) {
            let hwnd = self.shared.main_hwnd.load(Ordering::Relaxed) as Hwnd;
            restore_hwnd(hwnd);
        }

        pub fn poll(&self) -> Vec<TrayEvent> {
            let mut events = Vec::new();
            while let Ok(event) = self.rx.try_recv() {
                events.push(event);
            }
            events
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            let hwnd = self.shared.tray_hwnd.swap(0, Ordering::Relaxed) as Hwnd;
            if hwnd != 0 {
                unsafe {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
        }
    }

    fn run_tray(shared: Arc<Shared>) {
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class_name = wide("ZoneTradingTrayWindow");
            let wc = WndClassW {
                style: 0,
                lpfn_wnd_proc: wnd_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: instance,
                h_icon: 0,
                h_cursor: 0,
                hbr_background: 0,
                lpsz_menu_name: std::ptr::null(),
                lpsz_class_name: class_name.as_ptr(),
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instance,
                std::ptr::null_mut(),
            );
            if hwnd == 0 {
                return;
            }
            let raw = Arc::into_raw(Arc::clone(&shared)) as isize;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw);
            shared.tray_hwnd.store(hwnd as usize, Ordering::Relaxed);
            let tip = shared
                .labels
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .tip
                .clone();
            let mut data = notify_data(hwnd, load_app_icon(), &tip);
            Shell_NotifyIconW(NIM_ADD, &mut data);
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Arc::from_raw(raw as *const Shared));
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod other {
    use super::TrayEvent;

    #[derive(Default)]
    pub struct Tray;

    impl Tray {
        pub fn set_labels(&self, _tip: &str, _open: &str, _quit: &str) {}
        pub fn hide_to_tray(&self) -> bool {
            false
        }
        pub fn show_window(&self) {}
        pub fn poll(&self) -> Vec<TrayEvent> {
            Vec::new()
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub use other::Tray;
#[cfg(target_os = "windows")]
pub use win::Tray;
