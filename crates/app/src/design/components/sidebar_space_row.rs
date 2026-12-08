use gpui_kit::{
    App, FontWeight, IntoElement, Pixels, RenderOnce, ScrollHandle, SharedString, Window,
    assets::IconName, base::Button, component::Icon, div, prelude::*, px, rgb,
};

use super::{sidebar_row_focus::sidebar_row_focus, sidebar_spaces::ToggleSpace};
use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

#[derive(IntoElement)]
pub(super) struct SidebarSpaceRow {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) depth: usize,
    pub(super) expanded: bool,
    pub(super) index: usize,
    pub(super) on_toggle: ToggleSpace,
    pub(super) palette: Palette,
    pub(super) scroll: ScrollHandle,
    pub(super) height: Pixels,
}

impl RenderOnce for SidebarSpaceRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = SharedString::from(self.id);
        let focus = sidebar_row_focus(
            SharedString::from(format!("sidebar-space-focus:{id}")),
            self.scroll,
            self.index,
            false,
            window,
            cx,
        );
        let palette = self.palette;
        let action = if self.expanded { "Collapse" } else { "Expand" };
        Button::new(SharedString::from(format!("sidebar-space:{id}")))
            .track_focus(&focus)
            .aria_expanded(self.expanded)
            .accessibility_label(format!("{action} Space {}", self.name))
            .mx(px(space::SM))
            .h(self.height)
            .flex_shrink_0()
            .px(px(space::SM))
            .pl(px(space::SM + dimension::space_indent(self.depth)))
            .flex()
            .items_center()
            .justify_start()
            .gap(px(space::XS))
            .rounded(px(radius::SM))
            .text_size(px(typography::SECTION))
            .text_color(rgb(palette.nav_muted))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.bg(rgb(palette.nav_hover)))
            .focus_visible(|style| style.border_2().border_color(rgb(palette.focus)))
            .on_click(move |_, _, cx| (self.on_toggle)(&id, cx))
            .child(
                Icon::new(if self.expanded {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .size(px(typography::SECTION))
                .flex_shrink_0()
                .text_color(rgb(palette.nav_muted)),
            )
            .child(div().min_w(px(0.)).truncate().child(self.name))
    }
}
