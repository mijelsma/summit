use std::{rc::Rc, sync::Arc};

use gpui_kit::component::{
    ActiveTheme as _,
    input::{InputState, TextareaState},
};
use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, Render, RenderImage, ScrollHandle, Subscription,
    TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use matrix_workspace_core::{RemoteSignOutStatus, SignOutOutcome};

use crate::{
    WorkspaceStatus,
    account_session_state::AccountSessionState,
    demo_presentation,
    design::{
        components::{
            AccountSessionActions, AccountSessionPanelConfig, ImageThumbnailContent,
            MessageBodyFormat, MessageHeader, MessageRowAccessories, MessageRowStyle, SelectRoom,
            SidebarLayout, WorkspaceEmptyState, WorkspaceHeading, account_session_panel, composer,
            conversation_sidebar, image_thumbnail_frame, message_row, status_banner,
            workspace_empty_state, workspace_header,
        },
        follow_system_theme,
        tokens::{breakpoint, color, dimension, radius, space, typography},
    },
};

pub struct ComponentGallery {
    _system_theme: Subscription,
    sidebar_scroll: ScrollHandle,
    composer: Entity<TextareaState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    thumbnail: Arc<RenderImage>,
}

impl ComponentGallery {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            _system_theme: follow_system_theme(window, cx),
            sidebar_scroll: ScrollHandle::new(),
            composer: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder("Message #design-system")
                    .rows(2)
            }),
            username: cx
                .new(|cx| InputState::new(window, cx).placeholder("@you:example.org or username")),
            password: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("Password")
                    .masked(true)
            }),
            thumbnail: synthetic_thumbnail(),
        }
    }
}

impl Render for ComponentGallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.viewport_size().width;
        let is_narrow = width < px(breakpoint::NARROW);
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let presentation = demo_presentation();
        let workspace = presentation.workspace();
        let selected_room = workspace
            .selected_room()
            .expect("the gallery fixture must select a room");
        let message = selected_room.messages[2].clone();
        let no_op: SelectRoom = Rc::new(|_, _, _| {});

        div()
            .id("component-gallery")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(palette.surface_subtle))
            .text_color(rgb(palette.text))
            .p(px(space::XXL))
            .flex()
            .flex_col()
            .gap(px(space::XL))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Workspace component gallery"),
                    )
                    .child(
                        div()
                            .text_size(px(typography::BODY))
                            .text_color(rgb(palette.text_muted))
                            .child(
                                "Shared tokens, recurring components, and representative states.",
                            ),
                    ),
            )
            .child(section(
                "Core palette",
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(space::SM))
                    .child(swatch("Navigation", palette.nav_sidebar, palette))
                    .child(swatch("Active", palette.nav_active, palette))
                    .child(swatch("Accent", palette.accent, palette))
                    .child(swatch("Focus", palette.focus, palette))
                    .child(swatch("Surface", palette.surface, palette))
                    .child(swatch("Success", palette.success, palette))
                    .child(swatch("Warning", palette.warning, palette))
                    .child(swatch("Danger", palette.danger, palette)),
            ))
            .child(section(
                "Empty states",
                div()
                    .flex()
                    .when(is_narrow, |preview| preview.flex_col())
                    .gap(px(space::SM))
                    .children(
                        [
                            WorkspaceEmptyState::Workspace,
                            WorkspaceEmptyState::Unselected,
                            WorkspaceEmptyState::Channel,
                        ]
                        .into_iter()
                        .map(|state| {
                            div()
                                .min_h(px(156.))
                                .flex_1()
                                .flex()
                                .overflow_hidden()
                                .rounded(px(radius::MD))
                                .border_1()
                                .border_color(rgb(palette.border))
                                .child(workspace_empty_state(state, palette))
                        }),
                    ),
            ))
            .child(section(
                "Authentication and local data",
                div()
                    .overflow_hidden()
                    .rounded(px(radius::MD))
                    .border_1()
                    .border_color(rgb(palette.border))
                    .child(
                        div()
                            .id("gallery-account-signing-out")
                            .child(account_session_panel(
                                self.username.clone(),
                                self.password.clone(),
                                AccountSessionPanelConfig {
                                    state: AccountSessionState::SigningOut,
                                    password_sign_in_available: true,
                                    sso_providers: None,
                                    narrow: is_narrow,
                                    palette,
                                },
                                no_op_account_session_actions(),
                            )),
                    )
                    .child(
                        div()
                            .id("gallery-account-signed-out")
                            .child(account_session_panel(
                                self.username.clone(),
                                self.password.clone(),
                                AccountSessionPanelConfig {
                                    state: AccountSessionState::SignedOut(SignOutOutcome::new(
                                        RemoteSignOutStatus::Confirmed,
                                    )),
                                    password_sign_in_available: true,
                                    sso_providers: Some(vec![
                                        matrix_workspace_core::SignInProvider::new(
                                            "gitlab".into(),
                                            "GitLab".into(),
                                        ),
                                    ]),
                                    narrow: is_narrow,
                                    palette,
                                },
                                no_op_account_session_actions(),
                            )),
                    ),
            ))
            .child(section(
                "Status states",
                div()
                    .overflow_hidden()
                    .rounded(px(radius::MD))
                    .border_1()
                    .border_color(rgb(palette.border))
                    .child(status_banner(WorkspaceStatus::Preview, palette, None))
                    .child(status_banner(WorkspaceStatus::Offline, palette, None))
                    .child(status_banner(WorkspaceStatus::Error, palette, None)),
            ))
            .child(section(
                "Sidebar",
                div()
                    .w(px(248.))
                    .h(px(360.))
                    .overflow_hidden()
                    .rounded(px(radius::MD))
                    .child(conversation_sidebar(
                        workspace.name.clone(),
                        presentation.workspace_subtitle().map(str::to_owned),
                        workspace.rooms().to_vec(),
                        workspace.selected_room().map(|room| room.id.clone()),
                        presentation.direct_messages().to_vec(),
                        no_op,
                        SidebarLayout {
                            avatars: None,
                            back: None,
                            workspace_control: None,
                            account_control: None,
                            preferences: None,
                            compose: None,
                            search: None,
                            dm_filter: None,
                            invitations: Vec::new(),
                            start_direct_message: None,
                            channel_actions: None,
                            spaces: None,
                            destination: Default::default(),
                            navigation: None,
                            palette,
                            scroll: self.sidebar_scroll.clone(),
                        },
                    )),
            ))
            .child(section(
                "Conversation primitives",
                div()
                    .overflow_hidden()
                    .rounded(px(radius::MD))
                    .border_1()
                    .border_color(rgb(palette.border))
                    .bg(rgb(palette.surface))
                    .child(workspace_header(
                        WorkspaceHeading::Conversation {
                            name: crate::presentation::conversation_label(selected_room),
                            topic: selected_room.topic.clone(),
                            member_count: presentation.room_member_count(&selected_room.id),
                        },
                        is_narrow,
                        None,
                        None,
                        [],
                        palette,
                    ))
                    .child(
                        div().h(px(118.)).child(message_row(
                            2,
                            message.clone(),
                            presentation
                                .message_extras(&message.id)
                                .cloned()
                                .unwrap_or_default(),
                            MessageRowStyle {
                                narrow: is_narrow,
                                width: width - px(2. * space::XXL + 2.),
                                palette,
                                format: MessageBodyFormat::PreviewMarkdown,
                                header: MessageHeader::Full,
                            },
                            MessageRowAccessories {
                                author_photo: Some(self.thumbnail.clone()),
                                ..MessageRowAccessories::default()
                            },
                        )),
                    )
                    .child(composer(
                        self.composer.clone(),
                        crate::presentation::message_prompt(selected_room),
                        crate::design::components::ComposerPlacement::Conversation {
                            narrow: is_narrow,
                        },
                        palette,
                        None,
                    )),
            ))
            .child(section(
                "Image thumbnails",
                div().flex().flex_wrap().gap(px(space::MD)).children(
                    [
                        (
                            "gallery-thumbnail-ready",
                            ImageThumbnailContent::Ready(self.thumbnail.clone()),
                            "Synthetic mountain illustration",
                        ),
                        (
                            "gallery-thumbnail-loading",
                            ImageThumbnailContent::Status("Loading image…"),
                            "",
                        ),
                    ]
                    .map(|(id, content, description)| {
                        div()
                            .id(id)
                            .w(px(dimension::IMAGE_THUMBNAIL_WIDTH))
                            .max_w_full()
                            .child(image_thumbnail_frame(content, description.into(), palette))
                    }),
                ),
            ))
    }
}

fn synthetic_thumbnail() -> Arc<RenderImage> {
    let pixels = image::RgbaImage::from_fn(256, 144, |x, y| {
        let ridge = 47 + x.abs_diff(86) * 3 / 4;
        let far_ridge = 65 + x.abs_diff(164) / 2;
        image::Rgba(if y >= ridge {
            [90, 56, 122, 255]
        } else if y >= far_ridge {
            [146, 111, 178, 255]
        } else if (x.abs_diff(185).pow(2) + y.abs_diff(43).pow(2)) < 14 * 14 {
            [255, 231, 173, 255]
        } else {
            [205, 179, 220, 255]
        })
    });
    crate::raster_image::render_raster(image::DynamicImage::ImageRgba8(pixels))
}

fn section(title: &'static str, content: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .child(
            div()
                .text_size(px(typography::BODY))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(content)
}

fn swatch(label: &'static str, value: u32, palette: color::Palette) -> impl IntoElement {
    div()
        .w(px(128.))
        .overflow_hidden()
        .rounded(px(radius::SM))
        .border_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface))
        .child(div().h(px(48.)).bg(rgb(value)))
        .child(
            div()
                .p(px(space::SM))
                .text_size(px(typography::META))
                .child(label),
        )
}

fn no_op_account_session_actions() -> AccountSessionActions {
    AccountSessionActions {
        choose_password: None,
        submit_password: Rc::new(|_, _| {}),
        submit_sso: Rc::new(|_, _, _| {}),
        cancel_sso: Rc::new(|_, _| {}),
        sign_out: Rc::new(|_, _| {}),
        open_local_data: Rc::new(|_, _| {}),
    }
}
