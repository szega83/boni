//! Windows only: the "black bar above the window" workaround.
//!
//! The window has no system frame (`with_decorations(false)`), but winit keeps the caption style bits (`WS_CAPTION`, needed
//! for Aero Snap) on such a window and only hides the caption by answering `WM_NCCALCSIZE` with "the whole window is client
//! area". On some Windows 10 systems (driver / DWM combinations) the picture is then shifted down by the height of the
//! caption: a black bar above the window, and the mouse clicks land a caption's height away from where the pointer is
//! drawn. Windows 11 and most Windows 10 systems are not affected; a full screen window (which has no caption style) never
//! is, and neither resizing, minimising nor moving between monitors helps.
//!
//! The least invasive remedy that keeps the renderer and everything else as it is: on Windows 10 the caption bits are taken
//! off the window's style (the same change winit itself makes for a full screen window), and the frame is recalculated.
//! Our own title bar, edge resizing and window buttons do not depend on them. winit puts the bits back whenever it rewrites
//! the style (maximise, restore ...), so the check is repeated every frame; it is one cheap style read.
//!
//! `BONI_WIN_FRAME=keep` leaves the style alone, `BONI_WIN_FRAME=strip` does it on every Windows version.
//! Linux and macOS never use any of this.

// (the functions below are used by the Windows code and by the tests)
/// `WS_BORDER | WS_DLGFRAME`
#[cfg(any(target_os = "windows", test))]
const WS_CAPTION: u32 = 0x00C0_0000;
/// The first Windows 11 build number.
#[cfg(any(target_os = "windows", test))]
const WINDOWS_11_BUILD: u32 = 22000;

/// The style without the caption bits.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn without_caption(style: u32) -> u32 {
    style & !WS_CAPTION
}

/// Does this system get the workaround? `mode` is the value of `BONI_WIN_FRAME`, `build` the Windows build number.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn wanted(mode: Option<&str>, build: u32) -> bool {
    match mode {
        Some("keep") => false,
        Some("strip") => true,
        _ => build < WINDOWS_11_BUILD,
    }
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    const GWL_STYLE: i32 = -16;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    #[repr(C)]
    struct OsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        #[cfg(target_pointer_width = "64")]
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        #[cfg(target_pointer_width = "64")]
        fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
        #[cfg(target_pointer_width = "32")]
        #[link_name = "GetWindowLongW"]
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        #[cfg(target_pointer_width = "32")]
        #[link_name = "SetWindowLongW"]
        fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
        fn SetWindowPos(
            hwnd: isize,
            after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    /// The window to look after (0 = none: the workaround is not wanted).
    static WINDOW: AtomicIsize = AtomicIsize::new(0);

    fn windows_build() -> u32 {
        let mut info = OsVersionInfo {
            size: std::mem::size_of::<OsVersionInfo>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        // (RtlGetVersion tells the truth; GetVersionEx lies to programs without a manifest)
        let ok = unsafe { RtlGetVersion(&mut info) } == 0;
        if ok { info.build } else { u32::MAX }
    }

    /// Called once when the window exists.
    pub(crate) fn init(window: &impl HasWindowHandle) {
        let mode = std::env::var("BONI_WIN_FRAME").ok();
        if !super::wanted(mode.as_deref(), windows_build()) {
            return;
        }
        if let Ok(handle) = window.window_handle() {
            if let RawWindowHandle::Win32(h) = handle.as_raw() {
                WINDOW.store(h.hwnd.get(), Ordering::Relaxed);
                tick();
            }
        }
    }

    /// Takes the caption bits off again when winit has put them back.
    pub(crate) fn tick() {
        let hwnd = WINDOW.load(Ordering::Relaxed);
        if hwnd == 0 {
            return;
        }
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let wanted = super::without_caption(style as u32);
            if wanted == style as u32 {
                return;
            }
            SetWindowLongPtrW(hwnd, GWL_STYLE, wanted as isize);
            SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) use win32::{init, tick};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_caption_bits_are_taken_off() {
        let style = 0x00CF_0000 | 0x1000_0000; // caption, sysmenu, thick frame, min / max box, visible
        let plain = without_caption(style);
        assert_eq!(plain & WS_CAPTION, 0);
        assert_eq!(plain, 0x000F_0000 | 0x1000_0000);
        assert_eq!(without_caption(plain), plain);
    }

    #[test]
    fn windows_10_gets_the_workaround_and_windows_11_does_not_unless_asked() {
        assert!(wanted(None, 19045)); // Windows 10 22H2
        assert!(!wanted(None, 22000)); // Windows 11
        assert!(!wanted(None, 26100));
        assert!(!wanted(Some("keep"), 19045));
        assert!(wanted(Some("strip"), 26100));
        assert!(wanted(Some("anything else"), 19045));
    }
}
