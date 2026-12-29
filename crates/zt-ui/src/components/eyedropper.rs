//! Screen colour sampling: Win32 pixel capture on Windows, browser EyeDropper API on Web,
//! hidden on platforms that do not support it.
#[cfg(any(windows, target_arch = "wasm32"))]
use makepad_widgets::SignalToUI;
use makepad_widgets::{Cx, WidgetUid};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// High bit marks a freshly sampled `0x00RRGGBB` value; `0` means idle/cancelled.
const HAS_VALUE: u32 = 0x0100_0000;

static ACTIVE_PICKER: AtomicU64 = AtomicU64::new(0);
static PENDING_RGB: AtomicU32 = AtomicU32::new(0);
static PICKING: AtomicBool = AtomicBool::new(false);
/// The colour under the pointer while picking, with `HAS_VALUE` set; `0` when unknown.
static HOVER_RGB: AtomicU32 = AtomicU32::new(0);

/// What a click would pick right now, to show before it is picked.
pub fn hovering(owner: WidgetUid) -> Option<u32> {
    if !is_picking(owner) {
        return None;
    }
    let raw = HOVER_RGB.load(Ordering::Acquire);
    (raw & HAS_VALUE != 0).then_some(raw & 0x00ff_ffff)
}

#[cfg(target_arch = "wasm32")]
static WEB_SUPPORTED: AtomicBool = AtomicBool::new(false);

pub fn is_supported() -> bool {
    #[cfg(windows)]
    {
        true
    }
    #[cfg(target_arch = "wasm32")]
    {
        WEB_SUPPORTED.load(Ordering::Relaxed)
    }
    #[cfg(not(any(windows, target_arch = "wasm32")))]
    {
        false
    }
}

pub fn is_picking(owner: WidgetUid) -> bool {
    PICKING.load(Ordering::Relaxed) && ACTIVE_PICKER.load(Ordering::Relaxed) == owner.0
}

pub fn take_result(owner: WidgetUid) -> Option<u32> {
    if ACTIVE_PICKER.load(Ordering::Relaxed) != owner.0 {
        return None;
    }
    let raw = PENDING_RGB.swap(0, Ordering::AcqRel);
    if raw & HAS_VALUE != 0 {
        ACTIVE_PICKER.store(0, Ordering::Relaxed);
        PICKING.store(false, Ordering::Release);
        return Some(raw & 0x00ff_ffff);
    }
    None
}

pub fn start(cx: &mut Cx, owner: WidgetUid) {
    if !is_supported() || PICKING.swap(true, Ordering::AcqRel) {
        return;
    }
    ACTIVE_PICKER.store(owner.0, Ordering::Relaxed);
    PENDING_RGB.store(0, Ordering::Release);
    HOVER_RGB.store(0, Ordering::Release);

    #[cfg(windows)]
    {
        let _ = cx;
        std::thread::spawn(sample_windows_screen);
    }

    #[cfg(target_arch = "wasm32")]
    {
        cx.open_url("zt-eyedropper://pick", makepad_widgets::OpenUrlInPlace::No);
    }

    #[cfg(not(any(windows, target_arch = "wasm32")))]
    {
        let _ = cx;
        PICKING.store(false, Ordering::Release);
        ACTIVE_PICKER.store(0, Ordering::Relaxed);
    }
}

#[cfg(target_arch = "wasm32")]
// Called by the web page's JavaScript, so the symbol keeps its name.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn zt_eyedropper_set_supported(supported: u32) {
    WEB_SUPPORTED.store(supported != 0, Ordering::Relaxed);
    SignalToUI::set_ui_signal();
}

#[cfg(target_arch = "wasm32")]
// Called by the web page's JavaScript, so the symbol keeps its name.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn zt_eyedropper_finish(encoded: u32) {
    if encoded & HAS_VALUE != 0 {
        PENDING_RGB.store(encoded, Ordering::Release);
    } else {
        ACTIVE_PICKER.store(0, Ordering::Relaxed);
        PENDING_RGB.store(0, Ordering::Release);
        PICKING.store(false, Ordering::Release);
    }
    SignalToUI::set_ui_signal();
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn sample_windows_screen() {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    const VK_LBUTTON: i32 = 0x01;
    const VK_RBUTTON: i32 = 0x02;
    const VK_ESCAPE: i32 = 0x1B;

    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(vkey: i32) -> i16;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn GetDC(hwnd: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn ReleaseDC(hwnd: *mut core::ffi::c_void, hdc: *mut core::ffi::c_void) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn GetPixel(hdc: *mut core::ffi::c_void, x: i32, y: i32) -> u32;
    }

    let down = |vk: i32| unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };

    // Wait for the click that triggered the eyedropper button to release first.
    while down(VK_LBUTTON) {
        std::thread::sleep(std::time::Duration::from_millis(12));
    }

    let under_pointer = || -> Option<u32> {
        let mut pt = Point { x: 0, y: 0 };
        unsafe {
            if GetCursorPos(&mut pt) == 0 {
                return None;
            }
            let hdc = GetDC(core::ptr::null_mut());
            if hdc.is_null() {
                return None;
            }
            let colorref = GetPixel(hdc, pt.x, pt.y);
            ReleaseDC(core::ptr::null_mut(), hdc);
            let r = colorref & 0xFF;
            let g = (colorref >> 8) & 0xFF;
            let b = (colorref >> 16) & 0xFF;
            (colorref != 0xFFFF_FFFF).then_some((r << 16) | (g << 8) | b)
        }
    };

    let mut picked: Option<u32> = None;
    for _ in 0..1800 {
        if down(VK_ESCAPE) || down(VK_RBUTTON) {
            break;
        }
        if down(VK_LBUTTON) {
            picked = under_pointer();
            break;
        }
        // The colour a click would take, shown in the picker while the pointer moves.
        if let Some(rgb) = under_pointer() {
            let raw = HAS_VALUE | rgb;
            if HOVER_RGB.swap(raw, Ordering::AcqRel) != raw {
                SignalToUI::set_ui_signal();
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    HOVER_RGB.store(0, Ordering::Release);

    if let Some(rgb) = picked {
        PENDING_RGB.store(HAS_VALUE | rgb, Ordering::Release);
    } else {
        ACTIVE_PICKER.store(0, Ordering::Relaxed);
        PENDING_RGB.store(0, Ordering::Release);
        PICKING.store(false, Ordering::Release);
    }
    SignalToUI::set_ui_signal();
}
