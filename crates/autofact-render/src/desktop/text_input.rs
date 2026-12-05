// OS text, not a guessed US physical-key alphabet. No clipboard access.
pub(super) fn allowed_marker_char(c: char) -> bool {
    !c.is_control()
        && !matches!(c,'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}')
}
#[cfg(feature = "window")]
#[derive(Clone, Default)]
pub(crate) struct NativeTextInput(std::rc::Rc<std::cell::RefCell<Vec<char>>>);
#[cfg(feature = "window")]
pub(super) struct NativeTextCallback {
    pub(super) queue: NativeTextInput,
    pub(super) high_surrogate: Option<u16>,
}
#[cfg(feature = "window")]
impl minifb::InputCallback for NativeTextCallback {
    fn add_char(&mut self, point: u32) {
        // Win32 WM_CHAR may deliver UTF-16 pairs; X11 delivers full code points.
        if (0xd800..=0xdbff).contains(&point) {
            self.high_surrogate = Some(point as u16);
            return;
        }
        let code = if (0xdc00..=0xdfff).contains(&point) {
            let Some(hi) = self.high_surrogate.take() else {
                return;
            };
            0x10000 + ((u32::from(hi) - 0xd800) << 10) + (point - 0xdc00)
        } else {
            self.high_surrogate = None;
            point
        };
        if let Some(c) = char::from_u32(code).filter(|c| allowed_marker_char(*c)) {
            let mut q = self.queue.0.borrow_mut();
            if q.len() < 128 {
                q.push(c);
            }
        }
    }
}
#[cfg(feature = "window")]
impl NativeTextInput {
    pub(crate) fn install(window: &mut minifb::Window) -> Self {
        let shared = Self::default();
        window.set_input_callback(Box::new(NativeTextCallback {
            queue: shared.clone(),
            high_surrogate: None,
        }));
        shared
    }
    pub(crate) fn take(&self) -> ([char; 32], u8) {
        let mut out = ['\0'; 32];
        let mut q = self.0.borrow_mut();
        let len = q.len().min(32);
        out[..len].copy_from_slice(&q[..len]);
        q.clear();
        (out, len as u8)
    }
}
#[cfg(test)]
mod native_text_tests {
    use super::*;
    #[test]
    fn text_rejects_control_and_bidi_but_accepts_spanish() {
        for c in "José minería ñ áéíóú ¿?".chars() {
            assert!(allowed_marker_char(c));
        }
        for c in ['\n', '\r', '\t', '\u{202e}', '\u{200b}', '\u{2066}'] {
            assert!(!allowed_marker_char(c));
        }
    }
    #[cfg(feature = "window")]
    #[test]
    fn callback_preserves_unicode_and_utf16_pairs_and_drains() {
        use minifb::InputCallback;
        let queue = NativeTextInput::default();
        let mut callback = NativeTextCallback {
            queue: queue.clone(),
            high_surrogate: None,
        };
        for c in "José ñ".chars() {
            callback.add_char(c as u32);
        }
        callback.add_char(0xd83d);
        callback.add_char(0xde80);
        let (text, n) = queue.take();
        assert_eq!(text[..n as usize].iter().collect::<String>(), "José ñ🚀");
        assert_eq!(queue.take().1, 0);
    }
    #[cfg(feature = "window")]
    #[test]
    fn callback_queue_is_bounded_and_cannot_leak_old_text() {
        use minifb::InputCallback;
        let q = NativeTextInput::default();
        let mut c = NativeTextCallback {
            queue: q.clone(),
            high_surrogate: None,
        };
        for _ in 0..1000 {
            c.add_char('a' as u32);
        }
        assert_eq!(q.0.borrow().len(), 128);
        assert_eq!(q.take().1, 32);
        assert_eq!(q.take().1, 0);
    }
}
