//! External QA keyboard injector. Win32 SendInput, not a game dispatch or WM_CHAR cheat.
//! Refuses any foreground target except a visible Autofact window of the supplied PID.
#[cfg(windows)]
fn main() {
    use std::{ffi::c_void, mem::size_of, ptr};
    type Hwnd = *mut c_void;
    #[repr(C)]
    struct Keyboard {
        vk: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
    }
    #[repr(C)]
    struct Input {
        kind: u32,
        padding: u32,
        payload: [u64; 4],
    }
    struct Target {
        pid: u32,
        hwnd: Hwnd,
    }
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            callback: unsafe extern "system" fn(Hwnd, isize) -> i32,
            param: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        fn GetWindowTextW(hwnd: Hwnd, buf: *mut u16, max: i32) -> i32;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
        fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        fn GetForegroundWindow() -> Hwnd;
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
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
    assert_eq!(args.len(), 3, "usage: native_text_inject PID TEXT");
    let text = &args[2];
    assert!(text.chars().count() <= 128 && !text.chars().any(char::is_control));
    let mut target = Target {
        pid: args[1].parse().expect("PID"),
        hwnd: ptr::null_mut(),
    };
    unsafe {
        EnumWindows(find, &mut target as *mut Target as isize);
        assert!(!target.hwnd.is_null(), "No Autofact window for this PID");
        SetForegroundWindow(target.hwnd);
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert_eq!(
            GetForegroundWindow(),
            target.hwnd,
            "Refusing input to another application"
        );
        assert_eq!(size_of::<Input>(), 40); // x86_64 QA target, not a portable x86 layout.
        let mut inputs = vec![];
        for scan in text.encode_utf16() {
            for flags in [0x0004, 0x0004 | 0x0002] {
                let mut input = Input {
                    kind: 1,
                    padding: 0,
                    payload: [0; 4],
                };
                ptr::write(
                    input.payload.as_mut_ptr() as *mut Keyboard,
                    Keyboard {
                        vk: 0,
                        scan,
                        flags,
                        time: 0,
                        extra: 0,
                    },
                );
                inputs.push(input);
            }
        }
        let sent = SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<Input>() as i32,
        );
        assert_eq!(sent as usize, inputs.len(), "SendInput incomplete");
        println!(
            "SENDINPUT_UNICODE PASS: {} UTF-16 events, Autofact PID {}",
            sent, target.pid
        );
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("QA Unicode injector is Win32 x64 only; Linux uses X11 text input.");
    std::process::exit(2);
}
