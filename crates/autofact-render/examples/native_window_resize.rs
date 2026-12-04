//! External Win32 QA window resize. No game-side command or synthetic WM_SIZE.
//! Finds only a visible Autofact HWND belonging to the supplied process.
#[cfg(windows)]
fn main() {
    use std::{ffi::c_void, ptr};
    type Hwnd = *mut c_void;
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    struct Target {
        pid: u32,
        hwnd: Hwnd,
    }
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: unsafe extern "system" fn(Hwnd, isize) -> i32, param: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        fn GetWindowTextW(hwnd: Hwnd, buf: *mut u16, max: i32) -> i32;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
        fn GetWindowLongW(hwnd: Hwnd, index: i32) -> i32;
        fn AdjustWindowRectEx(rect: *mut Rect, style: u32, menu: i32, exstyle: u32) -> i32;
        fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32)
            -> i32;
        fn GetClientRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    }
    unsafe extern "system" fn find(hwnd: Hwnd, param: isize) -> i32 {
        let target = &mut *(param as *mut Target);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == target.pid && IsWindowVisible(hwnd) != 0 {
            let mut title = [0u16; 128];
            let n = GetWindowTextW(hwnd, title.as_mut_ptr(), 128);
            if n > 0 && String::from_utf16_lossy(&title[..n as usize]).starts_with("Autofact") {
                target.hwnd = hwnd;
                return 0;
            }
        }
        1
    }
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 4, "PID WIDTH HEIGHT");
    let (w, h): (i32, i32) = (args[2].parse().unwrap(), args[3].parse().unwrap());
    assert!((320..=1920).contains(&w) && (240..=1440).contains(&h));
    let mut target = Target {
        pid: args[1].parse().unwrap(),
        hwnd: ptr::null_mut(),
    };
    unsafe {
        EnumWindows(find, &mut target as *mut Target as isize);
        assert!(!target.hwnd.is_null());
        let mut r = Rect {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        assert_ne!(
            AdjustWindowRectEx(
                &mut r,
                GetWindowLongW(target.hwnd, -16) as u32,
                0,
                GetWindowLongW(target.hwnd, -20) as u32
            ),
            0
        );
        assert_ne!(
            SetWindowPos(
                target.hwnd,
                ptr::null_mut(),
                -r.left,
                -r.top,
                r.right - r.left,
                r.bottom - r.top,
                0x0004 | 0x0010
            ),
            0
        );
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_ne!(GetClientRect(target.hwnd, &mut r), 0);
        assert_eq!((r.right - r.left, r.bottom - r.top), (w, h));
        println!(
            "SETWINDOWPOS PASS: client {w}x{h}, Autofact PID {}",
            target.pid
        );
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Win32-only external resize pilot; Linux uses xdotool");
    std::process::exit(2);
}
