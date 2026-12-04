use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, FontWeight, IntoElement, KeyDownEvent, Render,
    Subscription, TestSupportExt as _, Window, actions,
    assets::IconName,
    component::{
        ActiveTheme as _, Selectable as _, WindowExt as _,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, rgb,
};

use super::{
    WorkspaceScreen,
    conversation_notifications::{
        ConversationNotifications, notification_rule_control, notification_rule_notice,
    },
};
use crate::{
    appearance_settings::AppearanceSettings,
    design::tokens::{breakpoint, color, dimension, space, typography},
    workspace_connection::WorkspaceConnection,
};

actions!(workspace, [OpenPreferences, OpenNotificationPreferences]);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Category {
    Appearance,
    Notifications,
}

impl Category {
    fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Notifications => "Notifications",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Appearance => IconName::Palette,
            Self::Notifications => IconName::Bell,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Appearance => "preferences-category-appearance",
            Self::Notifications => "preferences-category-notifications",
        }
    }
}

struct PreferencesDialog {
    category: Option<Category>,
    appearance: Entity<AppearanceSettings>,
    connection: Option<Entity<WorkspaceConnection>>,
    conversation_notifications: Option<Entity<ConversationNotifications>>,
    first_category: FocusHandle,
    second_category: FocusHandle,
    back: FocusHandle,
    _account: Option<Subscription>,
    _notification_rules: Option<Subscription>,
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
        let dialog = cx.new(|cx| {
            let connection = self.connection.clone();
            let account = connection.as_ref().map(|connection| {
                cx.observe(connection, |_: &mut PreferencesDialog, _, cx| cx.notify())
            });
            let conversation_notifications = self.conversation_notifications.clone();
            let notification_rules = conversation_notifications
                .as_ref()
                .map(|rules| cx.observe(rules, |_: &mut PreferencesDialog, _, cx| cx.notify()));
            PreferencesDialog {
                category: None,
                appearance: self.appearance.clone(),
                connection,
                conversation_notifications,
                first_category: cx.focus_handle(),
                second_category: cx.focus_handle(),
                back: cx.focus_handle(),
                _account: account,
                _notification_rules: notification_rules,
            }
        });
        if let Some(category) = category {
            dialog.update(cx, |dialog, cx| dialog.select_category(category, cx));
        }
        let settings = dialog.read(cx);
        let focus =
            if category.is_some() && window.viewport_size().width < px(breakpoint::NARROW) {
                &settings.back
            } else if category == Some(Category::Notifications) {
                &settings.second_category
            } else {
                &settings.first_category
            }
            .clone();
        window.open_dialog(cx, move |surface, window, _| {
            surface
                .title("Preferences")
                .width(px(dimension::PREFERENCES_WIDTH))
                .max_w(window.viewport_size().width - px(space::XL))
                // This dialog has no confirmation action. Enter belongs to
                // whichever settings control has focus.
                .keyboard(false)
                .child(dialog.clone())
        });
        focus.focus(window, cx);
    }
}

impl PreferencesDialog {
    fn select_category(&mut self, category: Category, cx: &mut Context<Self>) {
        self.category = Some(category);
        if category == Category::Notifications
            && let Some(connection) = &self.connection
        {
            connection.update(cx, |connection, cx| {
                connection.refresh_message_alert_permission(cx)
            });
        }
        cx.notify();
    }
}

impl Render for PreferencesDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = window.viewport_size().width < px(breakpoint::NARROW);
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let selected = self.category.or((!compact).then_some(Category::Appearance));
        div()
            .id("preferences-content")
            .test_support()
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    window.prevent_default();
                    cx.stop_propagation();
                    window.close_dialog(cx);
                }
            }))
            .min_w_0()
            .flex()
            .max_h((window.viewport_size().height - px(dimension::HEADER * 2.)).max(px(64.)))
            .overflow_y_scroll()
            .when(compact, |layout| layout.flex_col())
            .when(!compact || selected.is_none(), |layout| {
                layout.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::XS))
                        .when(!compact, |nav| {
                            nav.w(px(dimension::PREFERENCES_NAV_WIDTH))
                                .pr(px(space::MD))
                                .border_r_1()
                                .border_color(rgb(palette.border))
                        })
                        .children([Category::Appearance, Category::Notifications].map(
                            |category| {
                                Button::new(category.id())
                                    .ghost()
                                    .justify_start()
                                    .icon(category.icon())
                                    .label(category.label())
                                    .selected(selected == Some(category))
                                    .track_focus(match category {
                                        Category::Appearance => &self.first_category,
                                        Category::Notifications => &self.second_category,
                                    })
                                    .on_click(cx.listener(move |settings, _, window, cx| {
                                        settings.select_category(category, cx);
                                        if compact {
                                            settings.back.focus(window, cx);
                                        }
                                    }))
                            },
                        )),
                )
            })
            .children(selected.map(|category| {
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(space::MD))
                    .when(!compact, |panel| panel.pl(px(space::XL)))
                    .when(compact, |panel| {
                        panel.child(
                            Button::new("preferences-back")
                                .ghost()
                                .compact()
                                .icon(IconName::ArrowLeft)
                                .label("All preferences")
                                .track_focus(&self.back)
                                .on_click(cx.listener(|settings, _, window, cx| {
                                    let focus = match settings.category.take() {
                                        Some(Category::Notifications) => &settings.second_category,
                                        _ => &settings.first_category,
                                    };
                                    focus.focus(window, cx);
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        div()
                            .text_size(px(typography::TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(category.label()),
                    )
                    .child(match category {
                        Category::Appearance => div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(space::MD))
                            .child("Choose how Summit looks on this device.")
                            .child(self.appearance.clone())
                            .into_any_element(),
                        Category::Notifications => div().flex().flex_col().gap(px(space::LG))
                            .child(WorkspaceConnection::message_alert_settings(self.connection.as_ref(), cx))
                            .children(self.conversation_notifications.as_ref().and_then(|settings| {
                                let control = notification_rule_control(settings, false, cx)?;
                                Some(div().flex().flex_col().items_start().gap(px(space::SM))
                                    .child(div().text_size(px(typography::BODY)).font_weight(FontWeight::SEMIBOLD).child("Current conversation"))
                                    .child(div().text_size(px(typography::META)).text_color(rgb(palette.text_muted))
                                        .child("Synced with Matrix. Mentions only also includes your Matrix notification keywords."))
                                    .child(control)
                                    .children(notification_rule_notice(settings, palette, cx)))
                            })).into_any_element(),
                    })
            }))
    }
}
