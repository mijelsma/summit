use gpui_kit::{
    App, Context, Subscription, Window, WindowAppearance,
    component::{ActiveTheme as _, Theme, ThemeMode},
};
use matrix_workspace_core::AppearancePreference;

/// Keeps GPUI Kit's single theme owner aligned with the window appearance.
///
/// Retaining the returned subscription ties observation cleanup to the view.
pub(crate) fn follow_system_theme<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
) -> Subscription {
    apply_appearance(AppearancePreference::System, window, cx);
    observe_system_theme(window, cx, |_| AppearancePreference::System)
}

pub(crate) fn observe_system_theme<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    preference: fn(&T) -> AppearancePreference,
) -> Subscription {
    cx.observe_window_appearance(window, move |view, window, cx| {
        if preference(view) == AppearancePreference::System {
            apply_appearance(AppearancePreference::System, window, cx);
        }
    })
}

pub(crate) fn apply_appearance(
    preference: AppearancePreference,
    window: &mut Window,
    cx: &mut App,
) {
    let mode = theme_mode(preference, window.appearance());
    if cx.theme().mode != mode {
        Theme::change(mode, Some(window), cx);
    }
}

fn theme_mode(preference: AppearancePreference, system: WindowAppearance) -> ThemeMode {
    match preference {
        AppearancePreference::System => system.into(),
        AppearancePreference::Light => ThemeMode::Light,
        AppearancePreference::Dark => ThemeMode::Dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_manual_overrides_and_current_system_mode() {
        for system in [WindowAppearance::Light, WindowAppearance::Dark] {
            assert_eq!(
                theme_mode(AppearancePreference::System, system),
                system.into()
            );
            assert_eq!(
                theme_mode(AppearancePreference::Light, system),
                ThemeMode::Light
            );
            assert_eq!(
                theme_mode(AppearancePreference::Dark, system),
                ThemeMode::Dark
            );
        }
    }
}
