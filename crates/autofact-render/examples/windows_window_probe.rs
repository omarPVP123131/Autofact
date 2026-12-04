//! Actual Win32 regression probe: raw-window-handle must preserve opaque values.
#[cfg(windows)]
fn main() {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowLongPtrW(window: *mut std::ffi::c_void, index: i32) -> isize;
        fn IsWindow(window: *mut std::ffi::c_void) -> i32;
        fn PostMessageW(
            window: *mut std::ffi::c_void,
            message: u32,
            wparam: usize,
            lparam: isize,
        ) -> i32;
    }
    let mut window = minifb::Window::new(
        "Autofact Win32 handle probe",
        320,
        240,
        minifb::WindowOptions::default(),
    )
    .unwrap();
    let raw = window.get_window_handle();
    let borrowed = window
        .window_handle()
        .expect("valid Win32 handle, never dereference it");
    let RawWindowHandle::Win32(handle) = borrowed.as_raw() else {
        panic!("not Win32")
    };
    assert_eq!(handle.hwnd.get() as *mut std::ffi::c_void, raw);
    assert_eq!(
        handle
            .hinstance
            .expect("WGL requires a nonzero HINSTANCE")
            .get(),
        unsafe { GetWindowLongPtrW(raw, -6) }
    );
    for (message, wparam, lparam) in [
        (0x0010, 0, 0),
        (0x0104, 0x73, (1 << 29) | (0x3e << 16) | 1),
        (0x0010, 0, 0),
    ] {
        assert_ne!(unsafe { PostMessageW(raw, message, wparam, lparam) }, 0);
        window.update();
        assert!(
            window.take_close_request(),
            "close and Alt+F4 must be observable"
        );
        assert!(
            !window.take_close_request(),
            "close flag must reset after cancellation"
        );
        assert_ne!(
            unsafe { IsWindow(raw) },
            0,
            "request must not destroy HWND before confirmation"
        );
    }
    println!("WIN32_HANDLE_PROBE PASS: HWND/HINSTANCE, repeatable WM_CLOSE and Alt+F4 without destruction");
}
#[cfg(not(windows))]
fn main() {
    eprintln!("This probe must run as a Windows executable.");
    std::process::exit(2);
}
