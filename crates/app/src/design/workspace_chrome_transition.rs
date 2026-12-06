use std::time::Duration;

use gpui_kit::{App, Window};
use web_time::Instant;

use super::tokens::color::{Palette, for_workspace};

const DURATION: Duration = Duration::from_millis(800);

/// Keeps one color transition for all navigation chrome in a window.
pub(crate) struct WorkspaceChromeTransition {
    focused: bool,
    from: f32,
    started_at: Instant,
}

impl WorkspaceChromeTransition {
    pub(crate) fn new(focused: bool, now: Instant) -> Self {
        Self {
            focused,
            from: endpoint(focused),
            started_at: now,
        }
    }

    pub(crate) fn palette(
        &mut self,
        dark: bool,
        focused: bool,
        window: &Window,
        cx: &App,
    ) -> Palette {
        let progress = self.progress(focused, cx.background_executor().now(), cx.reduce_motion());
        if progress != endpoint(focused) {
            window.request_animation_frame();
        }
        for_workspace(dark, focused, progress)
    }

    fn progress(&mut self, focused: bool, now: Instant, reduce_motion: bool) -> f32 {
        if reduce_motion {
            *self = Self::new(focused, now);
            return self.from;
        }

        let elapsed = now.saturating_duration_since(self.started_at);
        let target = endpoint(self.focused);
        let current = if elapsed >= DURATION {
            target
        } else {
            let t = elapsed.as_secs_f32() / DURATION.as_secs_f32();
            let eased = t * t * (3. - 2. * t);
            self.from + (target - self.from) * eased
        };
        if self.focused != focused {
            // Retarget from the current color so a quick second toggle never
            // jumps to an endpoint or replays the previous transition.
            self.from = current;
            self.started_at = now;
            self.focused = focused;
        }
        current
    }
}

fn endpoint(focused: bool) -> f32 {
    f32::from(u8::from(focused))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_colors_interpolate_in_both_directions_and_reverse_from_the_current_frame() {
        let start = Instant::now();
        let mut transition = WorkspaceChromeTransition::new(false, start);
        assert_eq!(transition.progress(true, start, false), 0.);
        let midpoint = start + DURATION / 2;
        assert_eq!(transition.progress(true, midpoint, false), 0.5);
        assert_eq!(transition.progress(false, midpoint, false), 0.5);
        assert_eq!(
            transition.progress(false, midpoint + DURATION / 2, false),
            0.25
        );
        assert_eq!(transition.progress(false, midpoint + DURATION, false), 0.);
    }

    #[test]
    fn reduced_motion_finishes_the_transition_immediately() {
        let start = Instant::now();
        let mut transition = WorkspaceChromeTransition::new(true, start);
        assert_eq!(transition.progress(false, start, false), 1.);
        assert_eq!(transition.progress(false, start + DURATION / 2, true), 0.);
        assert_eq!(transition.progress(true, start + DURATION, true), 1.);
        assert_eq!(transition.progress(true, start + DURATION, false), 1.);
    }
}
