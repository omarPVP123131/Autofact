//! Application submission boundary. Desktop uses domain actions, never wire commands.
use super::*;
use autofact_core::{BeltAction, BeltActionResult};
pub(crate) enum Submission {
    Queued,
    Finished(BeltActionResult),
    NotSent,
}
impl Session {
    pub(crate) fn submit_belt_action(&mut self, a: BeltAction) -> Submission {
        #[cfg(not(target_arch = "wasm32"))]
        if self.lan_client {
            return if crate::native_lan::belt_results::queue(self, a) {
                Submission::Queued
            } else {
                let ticket = self.belt_feedback.start(a.kind());
                self.belt_feedback
                    .finish(ticket, crate::action_feedback::State::NotSent);
                Submission::NotSent
            };
        }
        let result = self.world.execute_belt_action(a, self.build_mode);
        let ticket = self.belt_feedback.start(a.kind());
        self.belt_feedback
            .finish(ticket, crate::action_feedback::State::Finished(result));
        Submission::Finished(result)
    }
}
