mod accessibility;
mod advanced;
mod appearance;
mod audio_and_video;
mod category;
mod language_and_region;
mod mark_as_read;
mod messages_and_media;
mod navigation;
mod notifications;
mod privacy_and_visibility;
mod theme_color_picker;
mod theme_preview;
mod workspace_pages;

use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, FontWeight, IntoElement, KeyDownEvent, Render,
    Role, ScrollHandle, Subscription, TestSupportExt as _, WeakEntity, Window, actions,
    assets::IconName,
    component::{
        ActiveTheme as _, WindowExt as _,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        scroll::Scrollbar,
    },
    div,
    prelude::*,
    px, rgb,
};

use matrix_workspace_core::{HomeUnreadDot, NavigationPreferences, TypingIndicatorVisibility};

use self::{
    category::Category, messages_and_media::messages_and_media, theme_preview::ThemePreview,
};

use super::{
    WorkspaceScreen,
    call_device_controls::CallDeviceControls,
    conversation_notifications::{
        ConversationNotifications, notification_rule_control, notification_rule_notice,
    },
    gif_preferences::GifSettingsForm,
};
use crate::{
    appearance_settings::AppearanceSettings,
    design::{
        components::{preference_form as form, preference_navigation_row},
        tokens::{breakpoint, color, dimension, space, typography},
    },
    local_preference_settings::LocalPreferenceSettings,
    workspace_connection::WorkspaceConnection,
};

actions!(
    workspace,
    [
        OpenPreferences,
        OpenAvailabilityPreferences,
        OpenNotificationPreferences
    ]
);

struct PreferencesDialog {
    category: Option<Category>,
    device_services: Option<(
        std::rc::Rc<dyn matrix_workspace_core::CallDeviceBackend>,
        Entity<LocalPreferenceSettings<matrix_workspace_core::CallDevicePreferences>>,
    )>,
    device_controls: Option<Entity<CallDeviceControls>>,
    appearance: Entity<AppearanceSettings>,
    theme_preview: Entity<ThemePreview>,
    navigation: Entity<LocalPreferenceSettings<NavigationPreferences>>,
    typing_indicator: Entity<LocalPreferenceSettings<TypingIndicatorVisibility>>,
    _typing_indicator: Subscription,
    home_unread_dot: Entity<LocalPreferenceSettings<HomeUnreadDot>>,
    _home_unread_dot: Subscription,
    _navigation: Subscription,
    connection: Option<Entity<WorkspaceConnection>>,
    conversation_notifications: Option<Entity<ConversationNotifications>>,
    categories: [(FocusHandle, Subscription); Category::ALL.len()],
    navigation_scroll: ScrollHandle,
    page_scroll: ScrollHandle,
    gif_form: Option<Entity<GifSettingsForm>>,
    back: FocusHandle,
    sidebar_workspace: Option<WeakEntity<WorkspaceScreen>>,
    _account: Option<Subscription>,
    _notification_rules: Option<Subscription>,
    _resize: Subscription,
}

impl WorkspaceScreen {
    pub(super) fn preferences_trigger(
        &self,
        style: ButtonCustomVariant,
        cx: &Context<Self>,
    ) -> AnyElement {
        Button::new("workspace-preferences")
            .compact()
            .custom(style)
            .icon(IconName::Settings)
            .accessibility_label("Preferences")
            .tooltip("Preferences")
            .track_focus(&self.preferences_focus)
            .on_click(cx.listener(|screen, _, window, cx| {
                screen.preferences_focus.focus(window, cx);
                screen.open_preferences(window, cx);
            }))
            .into_any_element()
    }

    pub fn open_preferences(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_preferences_at(None, window, cx);
    }

    pub(super) fn open_availability_preferences(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_preferences_at(Some(Category::Availability), window, cx);
    }

    pub(super) fn open_notification_preferences(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_preferences_at(Some(Category::Notifications), window, cx);
    }

    fn open_preferences_at(
        &self,
        category: Option<Category>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let sidebar_workspace = self
            .preferences_focus
            .is_focused(window)
            .then(|| cx.weak_entity());
        let dialog = cx.new(|cx| {
            let connection = self.connection.clone();
            let account = connection.as_ref().map(|connection| {
                cx.observe(connection, |_: &mut PreferencesDialog, _, cx| cx.notify())
            });
            let conversation_notifications = self.conversation_notifications.clone();
            let notification_rules = conversation_notifications
                .as_ref()
                .map(|rules| cx.observe(rules, |_: &mut PreferencesDialog, _, cx| cx.notify()));
            let resize = cx.observe_window_bounds(window, PreferencesDialog::window_resized);
            let navigation = self.navigation_settings.clone();
            let navigation_changes =
                cx.observe(&navigation, |_: &mut PreferencesDialog, _, cx| cx.notify());
            let typing_indicator = self.typing_indicator.clone();
            let typing_indicator_changes = cx
                .observe(&typing_indicator, |_: &mut PreferencesDialog, _, cx| {
                    cx.notify()
                });
            let home_unread_dot = self.home_unread_dot.clone();
            let home_unread_dot_changes = cx
                .observe(&home_unread_dot, |_: &mut PreferencesDialog, _, cx| {
                    cx.notify()
                });
            let navigation_scroll = ScrollHandle::new();
            let categories = Category::ALL.map(|category| {
                let focus = cx.focus_handle();
                let scroll = navigation_scroll.clone();
                let subscription = window.on_focus_in(&focus, cx, move |window, cx| {
                    scroll.scroll_to_item(category as usize);
                    window.defer(cx, |window, _| window.refresh());
                });
                (focus, subscription)
            });
            PreferencesDialog {
                category: (!is_compact(window)).then_some(Category::Availability),
                device_services: self.call_devices.clone(),
                device_controls: None,
                appearance: self.appearance.clone(),
                theme_preview: cx.new(|_| ThemePreview::default()),
                navigation,
                _navigation: navigation_changes,
                typing_indicator,
                _typing_indicator: typing_indicator_changes,
                home_unread_dot,
                _home_unread_dot: home_unread_dot_changes,
                connection,
                conversation_notifications,
                categories,
                navigation_scroll,
                page_scroll: ScrollHandle::new(),
                gif_form: self.gif_settings.as_ref().map(|settings| {
                    cx.new(|cx| GifSettingsForm::new(settings.clone(), window, cx))
                }),
                back: cx.focus_handle(),
                sidebar_workspace,
                _account: account,
                _notification_rules: notification_rules,
                _resize: resize,
            }
        });
        if let Some(category) = category {
            dialog.update(cx, |settings, cx| settings.select_category(category, cx));
        }
        let settings = dialog.read(cx);
        let focus = if category.is_some() && is_compact(window) {
            &settings.back
        } else {
            settings.category_focus(category.unwrap_or(Category::Availability))
        }
        .clone();
        window.open_dialog(cx, move |surface, window, cx| {
            let palette = color::for_dark_mode(cx.theme().is_dark());
            let closing = dialog.clone();
            surface
                .title("Preferences")
                .bg(rgb(palette.surface))
                .border_color(rgb(palette.border))
                .text_color(rgb(palette.text))
                .width(px(dimension::PREFERENCES_WIDTH))
                .centered()
                .p(px(dimension::PREFERENCES_HEADER_GUTTER))
                .pb_0()
                .max_w(window.viewport_size().width - px(space::XL))
                // This dialog has no confirmation action. Enter belongs to
                // whichever settings control has focus.
                .keyboard(false)
                .on_close(move |_, window, cx| {
                    closing.update(cx, |settings, cx| {
                        settings.stop_device_checks(cx);
                        settings.restore_compact_focus(window, cx)
                    });
                })
                .child(dialog.clone())
        });
        focus.focus(window, cx);
    }
}

fn is_compact(window: &Window) -> bool {
    window.viewport_size().width < px(breakpoint::NARROW)
}

impl PreferencesDialog {
    fn category_focus(&self, category: Category) -> &FocusHandle {
        &self.categories[category as usize].0
    }

    fn select_category(&mut self, category: Category, cx: &mut Context<Self>) {
        if self.category != Some(category) {
            self.page_scroll = ScrollHandle::new();
            self.category = Some(category);
            self.stop_device_checks(cx);
            if category == Category::AudioAndVideo {
                self.device_controls = self.device_services.as_ref().map(|(backend, defaults)| {
                    cx.new(|cx| CallDeviceControls::new(backend.clone(), defaults.clone(), cx))
                });
            }
        }
        if category == Category::Notifications
            && let Some(connection) = &self.connection
        {
            connection.update(cx, |connection, cx| {
                connection.refresh_message_alert_permission(cx)
            });
        }
        cx.notify();
    }

    fn stop_device_checks(&mut self, cx: &mut Context<Self>) {
        if let Some(controls) = self.device_controls.take() {
            controls.update(cx, |controls, cx| controls.stop_check(cx));
        }
    }

    fn restore_compact_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if is_compact(window)
            && let Some(workspace) = self
                .sidebar_workspace
                .as_ref()
                .and_then(WeakEntity::upgrade)
            && !workspace.read(cx).narrow_navigation.is_open
        {
            // Return to the visible entry point when the sidebar is hidden.
            let trigger = workspace.read(cx).narrow_navigation.trigger_focus.clone();
            trigger.focus(window, cx);
        }
    }

    fn window_resized(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if is_compact(window) {
            if self.category.is_some()
                && self
                    .categories
                    .iter()
                    .any(|(focus, _)| focus.is_focused(window))
            {
                // The category list disappears when the compact page is open.
                self.back.focus(window, cx);
            }
        } else {
            let category = *self.category.get_or_insert(Category::Availability);
            if self.back.is_focused(window) {
                self.category_focus(category).focus(window, cx);
            }
        }
        cx.notify();
    }

    fn category_content(
        &self,
        category: Category,
        palette: color::Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        match category {
            Category::Availability => workspace_pages::availability(
                WorkspaceConnection::working_hours_preferences(self.connection.as_ref(), cx),
                palette,
            ),
            Category::Notifications => notifications::notifications(
                WorkspaceConnection::message_alert_settings(self.connection.as_ref(), cx),
                self.conversation_notifications
                    .as_ref()
                    .and_then(|settings| {
                        let control = notification_rule_control(settings, false, cx)?;
                        Some(
                            div()
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap(px(space::SM))
                                .child(form::heading("Current conversation"))
                                .child(form::hint(
                                    "This rule applies only to the open conversation. Mentions include your Matrix keywords.",
                                    palette,
                                ))
                                .child(control)
                                .children(notification_rule_notice(settings, palette, cx)),
                        )
                    }),
                palette,
            ),
            Category::Navigation => navigation::navigation(&self.navigation, palette, cx),
            Category::Home => workspace_pages::home(&self.home_unread_dot, palette, cx),
            Category::Appearance => appearance::appearance(
                self.appearance.clone().into_any_element(),
                self.theme_preview.clone().into_any_element(),
                palette,
            ),
            Category::MessagesAndMedia => messages_and_media(
                self.gif_form.clone().map(IntoElement::into_any_element),
                &self.typing_indicator,
                palette,
                cx,
            ),
            Category::LanguageAndRegion => language_and_region::language_and_region(palette),
            Category::Accessibility => accessibility::accessibility(cx.reduce_motion(), palette),
            Category::MarkAsRead => mark_as_read::mark_as_read(palette),
            Category::AudioAndVideo => audio_and_video::audio_and_video(
                self.device_controls.clone().map(IntoElement::into_any_element),
                palette,
            ),
            Category::Advanced => advanced::advanced(palette),
            Category::PrivacyAndVisibility => privacy_and_visibility::privacy_and_visibility(
                WorkspaceConnection::notification_preview_preference(self.connection.as_ref(), cx),
                palette,
            ),
        }
        .into_any_element()
    }
}

impl Render for PreferencesDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = is_compact(window);
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let selected = self.category;
        div()
            .id("preferences-content")
            .test_support()
            .on_key_down(cx.listener(|settings, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    window.prevent_default();
                    cx.stop_propagation();
                    settings.stop_device_checks(cx);
                    window.close_dialog(cx);
                    settings.restore_compact_focus(window, cx);
                }
            }))
            .min_w_0()
            .flex()
            .h(px(dimension::PREFERENCES_HEIGHT)
                .min((window.viewport_size().height - px(dimension::HEADER * 3.)).max(px(72.))))
            .border_t_1()
            .border_color(rgb(palette.border))
            .when(compact, |layout| layout.flex_col())
            .when(!compact || selected.is_none(), |layout| {
                layout.child(
                    div()
                        .relative()
                        .flex_shrink_0()
                        .min_h_0()
                        .when(compact, |nav| nav.flex_1())
                        .when(!compact, |nav| nav.w(px(dimension::PREFERENCES_NAV_WIDTH)))
                        .child(
                            div()
                                .id("preferences-navigation")
                                .test_support()
                                .size_full()
                                .flex()
                                .flex_col()
                                .gap(px(space::XS))
                                .py(px(space::LG))
                                .pr(px(space::SM))
                                .overflow_y_scroll()
                                .track_scroll(&self.navigation_scroll)
                                .children(Category::ALL.map(|category| {
                                    let (id, label, icon) = category.details();
                                    preference_navigation_row(
                                        id,
                                        label,
                                        icon,
                                        selected == Some(category),
                                        self.category_focus(category),
                                        palette,
                                    )
                                    .on_click(cx.listener(
                                        move |settings, _, window, cx| {
                                            settings.select_category(category, cx);
                                            if compact {
                                                settings.back.focus(window, cx);
                                            } else {
                                                settings.category_focus(category).focus(window, cx);
                                            }
                                        },
                                    ))
                                })),
                        )
                        .child(Scrollbar::vertical(&self.navigation_scroll).viewport_from_layout()),
                )
            })
            .children(selected.map(|category| {
                div()
                    .id("preferences-page")
                    .test_support()
                    .min_w_0()
                    .min_h_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .when(compact, |page| {
                        page.child(
                            div().flex().flex_shrink_0().pt(px(space::LG)).child(
                                Button::new("preferences-back")
                                    .ghost()
                                    .compact()
                                    .icon(IconName::ArrowLeft)
                                    .label("All Preferences")
                                    .track_focus(&self.back)
                                    .on_click(cx.listener(|settings, _, window, cx| {
                                        if let Some(category) = settings.category.take() {
                                            settings.stop_device_checks(cx);
                                            settings.category_focus(category).focus(window, cx);
                                            cx.notify();
                                        }
                                    })),
                            ),
                        )
                    })
                    .child(
                        div()
                            .relative()
                            .min_h_0()
                            .flex_1()
                            .child(
                                div()
                                    .id("preferences-page-scroll")
                                    .test_support()
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(space::XL))
                                    .overflow_y_scroll()
                                    .track_scroll(&self.page_scroll)
                                    .pt(px(space::XL))
                                    .pb(px(space::XXL))
                                    .pr(px(space::MD))
                                    .when(!compact, |panel| panel.pl(px(space::XL)))
                                    .when(
                                        matches!(
                                            category,
                                            Category::Availability | Category::PrivacyAndVisibility
                                        ),
                                        |page| {
                                            page.child(
                                                div()
                                                    .text_size(px(typography::TITLE))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(category.details().1),
                                            )
                                        },
                                    )
                                    .child(self.category_content(category, palette, cx)),
                            )
                            .child(Scrollbar::vertical(&self.page_scroll).viewport_from_layout()),
                    )
            }))
    }
}

fn preference_save_error<T: Copy + PartialEq + 'static>(
    settings: &Entity<LocalPreferenceSettings<T>>,
    error_id: &'static str,
    retry_id: &'static str,
    message: &'static str,
    palette: color::Palette,
    cx: &App,
) -> Option<impl IntoElement> {
    settings.read(cx).save_failed.then(|| {
        let settings = settings.clone();
        div()
            .id(error_id)
            .test_support()
            .role(Role::Status)
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(space::SM))
            .child(form::hint(message, palette))
            .child(
                Button::new(retry_id)
                    .outline()
                    .compact()
                    .label("Retry")
                    .on_click(move |_, _, cx| {
                        settings.update(cx, |settings, cx| settings.change(|_| {}, cx));
                    }),
            )
    })
}
