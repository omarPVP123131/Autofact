//! Native-only session lifecycle. No global environment, window or file I/O here.
use crate::{FrameInput, SaveStorage, Session};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Start,
    Playing,
    ConfirmExit,
    Exited,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Continue,
    New,
    Demo,
    RequestExit,
    SaveExit,
    DiscardExit,
    CancelExit,
}
pub struct NativeFlow {
    pub screen: Screen,
    pub error: String,
    last_saved: Option<String>,
    world_revision: u64,
    pub(crate) pending_replace: Option<Choice>,
}
impl Default for NativeFlow {
    fn default() -> Self {
        Self {
            screen: Screen::Start,
            error: String::new(),
            last_saved: None,
            world_revision: 0,
            pending_replace: None,
        }
    }
}
impl NativeFlow {
    pub fn blocks_play(&self) -> bool {
        self.screen != Screen::Playing
    }
    pub fn dirty(&self, s: &Session) -> bool {
        self.last_saved.as_ref() != Some(&s.world.save_to_string())
    }
    pub fn mark_saved(&mut self, text: String) {
        self.last_saved = Some(text);
    }
    pub(crate) fn saved_world(&self) -> Option<&str> {
        self.last_saved.as_deref()
    }
    pub(crate) fn world_revision(&self) -> u64 {
        self.world_revision
    }
    pub(crate) fn mark_loaded(&mut self, text: String) {
        self.last_saved = Some(text);
        self.world_revision = self.world_revision.wrapping_add(1);
    }
    pub(crate) fn begin_unsaved_world(&mut self) {
        self.last_saved = None;
        self.world_revision = self.world_revision.wrapping_add(1);
    }
    pub fn request_exit(&mut self, s: &Session) {
        if self.screen == Screen::ConfirmExit || self.screen == Screen::Exited {
            return;
        }
        self.error.clear();
        self.pending_replace = None;
        self.screen = if self.screen == Screen::Start || !self.dirty(s) {
            Screen::Exited
        } else {
            Screen::ConfirmExit
        };
    }
    pub(crate) fn request_replace(&mut self, s: &mut Session, choice: Choice, w: usize, h: usize) {
        if self.blocks_play() {
            return;
        }
        self.error.clear();
        if self.dirty(s) {
            self.pending_replace = Some(choice);
            self.screen = Screen::ConfirmExit;
        } else {
            self.replace_now(s, choice, w, h);
        }
    }
    fn replace_now(&mut self, s: &mut Session, choice: Choice, w: usize, h: usize) {
        if choice == Choice::New {
            s.start_new_progression(w, h);
        } else {
            s.world = crate::World::demo();
            s.reset_metrics();
            s.clear_selection();
        }
        self.begin_unsaved_world();
        self.screen = Screen::Playing;
        self.pending_replace = None;
    }
    fn finish_or_replace(&mut self, s: &mut Session, w: usize, h: usize) {
        if let Some(choice) = self.pending_replace.take() {
            self.replace_now(s, choice, w, h);
        } else {
            self.screen = Screen::Exited;
        }
    }
    pub fn choose<S: SaveStorage>(
        &mut self,
        choice: Choice,
        s: &mut Session,
        storage: &mut S,
        w: usize,
        h: usize,
    ) {
        self.error.clear();
        match (self.screen, choice) {
            (Screen::Start, Choice::Continue) => {
                match storage.load().and_then(|text| s.world.load_from_str(&text)) {
                    Ok(()) => {
                        s.reset_metrics();
                        s.clear_selection();
                        self.mark_loaded(s.world.save_to_string());
                        self.screen = Screen::Playing;
                    }
                    Err(e) => self.error = format!("No se pudo continuar: {e}"),
                }
            }
            (Screen::Start, Choice::New) => {
                s.start_new_progression(w, h);
                self.begin_unsaved_world();
                self.screen = Screen::Playing;
            }
            (Screen::Start, Choice::Demo) => {
                s.world = crate::World::demo();
                s.reset_metrics();
                self.begin_unsaved_world();
                self.screen = Screen::Playing;
            }
            (_, Choice::RequestExit) => self.request_exit(s),
            (Screen::ConfirmExit, Choice::CancelExit) => {
                self.pending_replace = None;
                self.screen = Screen::Playing;
            }
            (Screen::ConfirmExit, Choice::DiscardExit) => self.finish_or_replace(s, w, h),
            (Screen::ConfirmExit, Choice::SaveExit) => {
                let text = s.world.save_to_string();
                match storage.save(&text) {
                    Ok(()) => {
                        self.last_saved = Some(text);
                        self.finish_or_replace(s, w, h);
                    }
                    Err(e) => self.error = format!("No se pudo guardar: {e}"),
                }
            }
            _ => {}
        }
    }
    /// Observe successful keyboard saves/loads, including load canonicalization.
    /// Baseline is the data actually persisted, NOT the post-tick running world.
    pub fn update<S: SaveStorage>(
        &mut self,
        s: &mut Session,
        dt: f32,
        w: usize,
        h: usize,
        input: &FrameInput,
        storage: &mut S,
    ) {
        if self.blocks_play() {
            return;
        }
        if input.new_starter_pressed {
            self.request_replace(s, Choice::New, w, h);
            return;
        }
        struct Observed<'a, S> {
            storage: &'a mut S,
            baseline: Option<String>,
            loaded: bool,
        }
        impl<S: SaveStorage> SaveStorage for Observed<'_, S> {
            fn save(&mut self, text: &str) -> Result<(), String> {
                self.storage.save(text)?;
                self.baseline = Some(text.into());
                Ok(())
            }
            fn load(&mut self) -> Result<String, String> {
                let text = self.storage.load()?;
                let mut world = crate::World::new();
                world.load_from_str(&text)?;
                self.baseline = Some(world.save_to_string());
                self.loaded = true;
                Ok(text)
            }
        }
        let mut observed = Observed {
            storage,
            baseline: None,
            loaded: false,
        };
        s.update(dt, w, h, input, &mut observed);
        if input.new_starter_pressed {
            self.begin_unsaved_world();
        }
        if let Some(text) = observed.baseline {
            if observed.loaded {
                self.mark_loaded(text);
            } else {
                self.mark_saved(text);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HudConfig, World};
    #[derive(Default)]
    struct Disk {
        slot: Option<String>,
        fail: bool,
    }
    impl SaveStorage for Disk {
        fn save(&mut self, s: &str) -> Result<(), String> {
            if self.fail {
                return Err("disk failed".into());
            }
            self.slot = Some(s.into());
            Ok(())
        }
        fn load(&mut self) -> Result<String, String> {
            self.slot.clone().ok_or("missing".into())
        }
    }
    fn setup() -> (NativeFlow, Session, Disk) {
        (
            NativeFlow::default(),
            Session::new(
                World::demo(),
                HudConfig::from_preset("immersive"),
                1100,
                820,
            ),
            Disk::default(),
        )
    }
    #[test]
    fn startup_freezes_the_world_and_blocks_save() {
        let (mut f, mut s, mut d) = setup();
        let before = s.world.save_to_string();
        f.update(
            &mut s,
            1.,
            1100,
            820,
            &FrameInput {
                save_pressed: true,
                ..FrameInput::default()
            },
            &mut d,
        );
        assert_eq!(s.world.save_to_string(), before);
        assert!(d.slot.is_none());
    }
    #[test]
    fn continue_failure_stays_on_start_and_preserves_world() {
        let (mut f, mut s, mut d) = setup();
        let before = s.world.save_to_string();
        for text in [None, Some("UNKNOWN record\n".into())] {
            d.slot = text;
            f.choose(Choice::Continue, &mut s, &mut d, 1100, 820);
            assert_eq!(f.screen, Screen::Start);
            assert_eq!(s.world.save_to_string(), before);
            assert!(!f.error.is_empty());
        }
    }
    #[test]
    fn continue_and_unchanged_exit_never_write() {
        let (mut f, mut s, mut d) = setup();
        d.slot = Some("BACKPACK 0 123 0 0 0 0 0 0 0\n".into());
        f.choose(Choice::Continue, &mut s, &mut d, 1100, 820);
        assert!(!f.dirty(&s));
        f.request_exit(&s);
        assert_eq!(f.screen, Screen::Exited);
        assert!(d.slot.unwrap().starts_with("BACKPACK"));
    }
    #[test]
    fn new_session_preserves_previous_save_until_explicit_save() {
        let (mut f, mut s, mut d) = setup();
        d.slot = Some("previous".into());
        f.choose(Choice::New, &mut s, &mut d, 1100, 820);
        assert_eq!(f.screen, Screen::Playing);
        assert!(f.dirty(&s));
        assert_eq!(d.slot.as_deref(), Some("previous"));
    }
    #[test]
    fn close_cancel_then_close_discard_is_repeatable() {
        let (mut f, mut s, mut d) = setup();
        f.choose(Choice::Demo, &mut s, &mut d, 1100, 820);
        s.paused = true;
        for _ in 0..2 {
            f.request_exit(&s);
            assert_eq!(f.screen, Screen::ConfirmExit);
            f.choose(Choice::CancelExit, &mut s, &mut d, 1100, 820);
            assert_eq!(f.screen, Screen::Playing);
            assert!(s.paused);
        }
        f.request_exit(&s);
        f.choose(Choice::DiscardExit, &mut s, &mut d, 1100, 820);
        assert_eq!(f.screen, Screen::Exited);
        assert!(d.slot.is_none());
    }
    #[test]
    fn save_exit_failure_keeps_modal_world_and_old_save() {
        let (mut f, mut s, mut d) = setup();
        f.choose(Choice::Demo, &mut s, &mut d, 1100, 820);
        let before = s.world.save_to_string();
        d.slot = Some("old".into());
        d.fail = true;
        f.request_exit(&s);
        f.choose(Choice::SaveExit, &mut s, &mut d, 1100, 820);
        assert_eq!(f.screen, Screen::ConfirmExit);
        assert_eq!(s.world.save_to_string(), before);
        assert_eq!(d.slot.as_deref(), Some("old"));
        assert!(!f.error.is_empty());
        d.fail = false;
        f.choose(Choice::SaveExit, &mut s, &mut d, 1100, 820);
        assert_eq!(f.screen, Screen::Exited);
        assert_eq!(d.slot, Some(before));
    }
    #[test]
    fn successful_keyboard_save_and_load_update_dirty_baseline() {
        let (mut f, mut s, mut d) = setup();
        f.choose(Choice::Demo, &mut s, &mut d, 1100, 820);
        f.update(
            &mut s,
            0.,
            1100,
            820,
            &FrameInput {
                save_pressed: true,
                ..FrameInput::default()
            },
            &mut d,
        );
        assert!(!f.dirty(&s));
        s.world.backpack.add(crate::ItemType::Plate, 7);
        assert!(f.dirty(&s));
        f.update(
            &mut s,
            0.,
            1100,
            820,
            &FrameInput {
                load_pressed: true,
                ..FrameInput::default()
            },
            &mut d,
        );
        assert!(!f.dirty(&s));
    }
    #[test]
    fn failed_keyboard_save_does_not_clear_dirty() {
        let (mut f, mut s, mut d) = setup();
        f.choose(Choice::Demo, &mut s, &mut d, 1100, 820);
        d.fail = true;
        f.update(
            &mut s,
            0.,
            1100,
            820,
            &FrameInput {
                save_pressed: true,
                ..FrameInput::default()
            },
            &mut d,
        );
        assert!(f.dirty(&s));
    }
    #[test]
    fn replacing_dirty_world_requires_cancel_discard_or_successful_save() {
        for choice in [Choice::New, Choice::Demo] {
            let (mut f, mut s, mut disk) = setup();
            f.choose(Choice::Demo, &mut s, &mut disk, 1100, 820);
            s.world.backpack.add(crate::ItemType::Plate, 777);
            let before = s.world.save_to_string();
            f.request_replace(&mut s, choice, 1100, 820);
            assert_eq!(f.screen, Screen::ConfirmExit);
            assert_eq!(before, s.world.save_to_string());
            f.choose(Choice::CancelExit, &mut s, &mut disk, 1100, 820);
            assert_eq!(before, s.world.save_to_string());
            assert!(f.pending_replace.is_none());
            f.request_replace(&mut s, choice, 1100, 820);
            disk.fail = true;
            f.choose(Choice::SaveExit, &mut s, &mut disk, 1100, 820);
            assert_eq!(f.screen, Screen::ConfirmExit);
            assert_eq!(before, s.world.save_to_string());
            assert!(!f.error.is_empty());
            disk.fail = false;
            f.choose(Choice::SaveExit, &mut s, &mut disk, 1100, 820);
            assert_eq!(disk.slot, Some(before.clone()));
            assert_eq!(f.screen, Screen::Playing);
            assert_ne!(s.world.save_to_string(), before);
            assert!(f.saved_world().is_none());
        }
    }
    #[test]
    fn keyboard_new_dirty_world_and_discard_are_protected() {
        let (mut f, mut s, mut d) = setup();
        f.choose(Choice::Demo, &mut s, &mut d, 1100, 820);
        let before = s.world.save_to_string();
        f.update(
            &mut s,
            0.,
            1100,
            820,
            &FrameInput {
                new_starter_pressed: true,
                ..Default::default()
            },
            &mut d,
        );
        assert_eq!(f.screen, Screen::ConfirmExit);
        assert_eq!(s.world.save_to_string(), before);
        f.choose(Choice::DiscardExit, &mut s, &mut d, 1100, 820);
        assert_eq!(f.screen, Screen::Playing);
        assert!(d.slot.is_none());
        assert!(f.pending_replace.is_none());
    }
}
