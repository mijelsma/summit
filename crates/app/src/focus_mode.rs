mod duration;

pub(crate) use duration::FocusDuration;
use gpui_kit::{App, Global, Task};

/// Shared by the workspaces in one running app, independently of Matrix accounts.
pub(crate) struct FocusMode {
    session: Option<FocusSession>,
}

struct FocusSession {
    duration: FocusDuration,
    _timer: Option<Task<()>>,
}

impl Global for FocusMode {}

impl FocusMode {
    pub(crate) fn is_active(cx: &App) -> bool {
        Self::duration(cx).is_some()
    }

    pub(crate) fn duration(cx: &App) -> Option<FocusDuration> {
        cx.try_global::<Self>()?
            .session
            .as_ref()
            .map(|session| session.duration)
    }

    pub(crate) fn start(cx: &mut App) {
        if !Self::is_active(cx) {
            Self::start_session(FocusDuration::default(), cx);
        }
    }

    pub(crate) fn stop(cx: &mut App) {
        cx.set_global(Self { session: None });
    }

    pub(crate) fn set_duration(duration: FocusDuration, cx: &mut App) {
        if Self::is_active(cx) {
            Self::start_session(duration, cx);
        }
    }

    fn start_session(duration: FocusDuration, cx: &mut App) {
        let timer = duration.timeout().map(|timeout| {
            let deadline = cx.background_executor().timer(timeout);
            cx.spawn(async move |cx| {
                deadline.await;
                cx.update(Self::stop);
            })
        });
        // Replacing or ending the session drops its timer, so an earlier
        // deadline cannot turn off a later session.
        cx.set_global(Self {
            session: Some(FocusSession {
                duration,
                _timer: timer,
            }),
        });
    }
}
