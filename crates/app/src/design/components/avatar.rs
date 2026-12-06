use std::{
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::Arc,
};

use gpui_kit::{
    AnyElement, Div, FontWeight, IntoElement, ObjectFit, RenderImage, TestSupportExt as _, canvas,
    div, img, prelude::*, px, rgb,
};

use matrix_workspace_core::MemberAvatar;

use crate::{
    conversation_avatars::ConversationAvatars,
    design::tokens::{color::Palette, dimension, radius, typography},
};

pub(crate) fn direct_conversation_avatar(
    name: &str,
    room_id: &str,
    reference: Option<&MemberAvatar>,
    avatars: Option<Rc<ConversationAvatars>>,
    palette: Palette,
) -> AnyElement {
    let initials = initials(name);
    let (Some(avatars), Some(reference)) = (avatars, reference.cloned()) else {
        return sidebar_avatar(initials, None, false, palette).into_any_element();
    };
    let room_id = room_id.to_owned();
    // The full sidebar keeps offscreen rows mounted for keyboard focus.
    // Prepaint knows their actual clipped bounds, including after scrolling.
    canvas(
        move |bounds, window, cx| {
            if bounds.intersect(&window.content_mask().bounds).is_empty() {
                return None;
            }
            let photo = avatars.photo(&room_id, &reference, window, cx);
            let mut element = sidebar_avatar(initials, photo, false, palette).into_any_element();
            element.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
            Some(element)
        },
        |_, element, window, cx| {
            if let Some(mut element) = element {
                element.paint(window, cx);
            }
        },
    )
    .size(px(dimension::COMPACT_AVATAR))
    .flex_shrink_0()
    .into_any_element()
}

pub(super) fn initials(name: &str) -> String {
    name.trim_start_matches('@')
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

pub(super) fn sidebar_avatar(
    initials: String,
    photo: Option<Arc<RenderImage>>,
    online: bool,
    palette: Palette,
) -> impl IntoElement {
    avatar_face(initials, photo, AvatarStyle::Compact, palette)
        .relative()
        .when(online, |avatar| {
            avatar.child(
                div()
                    .absolute()
                    .right(px(-2.))
                    .bottom(px(-2.))
                    .size(px(7.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(palette.nav_sidebar))
                    .bg(rgb(palette.success)),
            )
        })
}

#[derive(Clone, Copy)]
pub(crate) enum AvatarStyle<'a> {
    Compact,
    Profile,
    Workspace,
    Author(&'a str),
}

pub(crate) fn avatar(
    label: &str,
    picture: Option<Arc<RenderImage>>,
    style: AvatarStyle<'_>,
    palette: Palette,
) -> Div {
    avatar_face(initials(label), picture, style, palette)
}

fn avatar_face(
    initials: String,
    picture: Option<Arc<RenderImage>>,
    style: AvatarStyle<'_>,
    palette: Palette,
) -> Div {
    let accent = (palette.accent_soft, palette.accent);
    let (size, corner, text, (background, foreground)) = match style {
        AvatarStyle::Compact => (
            dimension::COMPACT_AVATAR,
            radius::SM,
            typography::SECTION,
            accent,
        ),
        AvatarStyle::Profile => (
            dimension::PROFILE_AVATAR,
            radius::MD,
            typography::TITLE,
            accent,
        ),
        AvatarStyle::Workspace => (
            dimension::WORKSPACE_MARK,
            radius::MD,
            typography::BODY,
            (palette.nav_text, palette.nav_sidebar),
        ),
        AvatarStyle::Author(sender) => (
            dimension::AVATAR,
            radius::MD,
            typography::BODY,
            author_colors(sender, palette),
        ),
    };
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(corner))
        .bg(rgb(background))
        .text_color(rgb(foreground))
        .text_size(px(text))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|avatar| match picture {
            None => avatar.child(initials),
            Some(image) => avatar.child(
                img(image)
                    .size_full()
                    .rounded(px(corner))
                    .object_fit(ObjectFit::Cover)
                    .id("avatar-photo")
                    .test_support(),
            ),
        })
}

fn author_colors(sender: &str, palette: Palette) -> (u32, u32) {
    let colors = [
        (palette.avatar_blue, palette.avatar_blue_text),
        (palette.avatar_gold, palette.avatar_gold_text),
        (palette.avatar_green, palette.avatar_green_text),
        (palette.avatar_lilac, palette.avatar_lilac_text),
    ];
    let mut hash = DefaultHasher::new();
    sender.hash(&mut hash);
    colors[(hash.finish() % colors.len() as u64) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_initials_from_the_first_two_words() {
        assert_eq!(initials("Maya Chen"), "MC");
        assert_eq!(initials("Riley"), "R");
        assert_eq!(initials("@alice:example.org"), "A");
    }
}
