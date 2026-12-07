//! Shared baseline tokens for the 0.1.0 workspace interface.

pub mod color {
    use gpui_kit::{Interpolate, Rgba, rgb};

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Palette {
        pub nav_rail: u32,
        pub nav_sidebar: u32,
        pub nav_hover: u32,
        pub nav_border: u32,
        pub nav_search: u32,
        pub nav_active: u32,
        pub nav_active_text: u32,
        pub nav_active_focus: u32,
        pub nav_text: u32,
        pub nav_muted: u32,
        pub surface: u32,
        pub surface_subtle: u32,
        pub surface_hover: u32,
        pub border: u32,
        pub border_strong: u32,
        pub control_border: u32,
        pub text: u32,
        pub text_muted: u32,
        pub accent: u32,
        pub accent_soft: u32,
        pub focus: u32,
        pub tab_indicator: u32,
        pub success: u32,
        pub warning: u32,
        pub warning_soft: u32,
        pub danger: u32,
        pub danger_soft: u32,
        pub avatar_blue: u32,
        pub avatar_blue_text: u32,
        pub avatar_gold: u32,
        pub avatar_gold_text: u32,
        pub avatar_green: u32,
        pub avatar_green_text: u32,
        pub avatar_lilac: u32,
        pub avatar_lilac_text: u32,
    }

    pub const LIGHT: Palette = Palette {
        nav_rail: 0x36264e,
        nav_sidebar: 0x423052,
        nav_hover: 0x554264,
        nav_border: 0x6a5878,
        nav_search: 0x5d4a72,
        nav_active: 0xf3e7f8,
        nav_active_text: 0x36183d,
        nav_active_focus: 0x6a3771,
        nav_text: 0xfffaff,
        nav_muted: 0xd8cadb,
        surface: 0xffffff,
        surface_subtle: 0xf8f7fa,
        surface_hover: 0xf4f1f5,
        border: 0xe7e3e8,
        border_strong: 0xc9c3cb,
        control_border: 0x827c85,
        text: 0x1d1c1d,
        text_muted: 0x6f6871,
        accent: 0x5b4ab3,
        accent_soft: 0xeeebff,
        focus: 0x98d6ff,
        tab_indicator: 0x6346a2,
        success: 0x217a4a,
        warning: 0x8a5a00,
        warning_soft: 0xfff4d6,
        danger: 0xb42318,
        danger_soft: 0xffe9e7,
        avatar_blue: 0xdff1fb,
        avatar_blue_text: 0x126b94,
        avatar_gold: 0xffedcc,
        avatar_gold_text: 0x8a5500,
        avatar_green: 0xdff4e9,
        avatar_green_text: 0x19613b,
        avatar_lilac: 0xeee7ff,
        avatar_lilac_text: 0x5c3a9e,
    };

    pub const DARK: Palette = Palette {
        nav_rail: 0x341939,
        nav_sidebar: 0x211725,
        nav_hover: 0x2b2030,
        nav_border: 0x46324a,
        nav_search: 0x61405f,
        nav_active: 0x9657a2,
        nav_active_text: 0xfffaff,
        nav_active_focus: 0xffe6ff,
        nav_text: 0xfffaff,
        nav_muted: 0xd8ccd9,
        surface: 0x1b1e22,
        surface_subtle: 0x24272b,
        surface_hover: 0x2b2e33,
        border: 0x35383d,
        border_strong: 0x565960,
        control_border: 0x777a81,
        text: 0xe8e8e8,
        text_muted: 0xababad,
        accent: 0xa89cf0,
        accent_soft: 0x302a55,
        focus: 0xa2d9ff,
        tab_indicator: 0xe2acee,
        success: 0x73c991,
        warning: 0xf0b95d,
        warning_soft: 0x4a3820,
        danger: 0xff8a80,
        danger_soft: 0x4c2626,
        avatar_blue: 0x213f4f,
        avatar_blue_text: 0xa9dff5,
        avatar_gold: 0x49391f,
        avatar_gold_text: 0xffd88a,
        avatar_green: 0x203e31,
        avatar_green_text: 0xa4e4bf,
        avatar_lilac: 0x372d54,
        avatar_lilac_text: 0xd5c4ff,
    };

    pub(crate) const MODAL_BACKDROP: u32 = 0x00000085;

    pub(crate) type ThemeSwatch = (&'static str, [u32; 2]);

    pub(crate) const THEME_SWATCHES: [(&str, &[ThemeSwatch]); 4] = [
        (
            "Single color",
            &[
                ("Summit Plum", [0x6a3771, 0x36264e]),
                ("Ember", [0xe47c46, 0x8c321c]),
                ("Amber", [0xffe894, 0xc98a16]),
                ("Evergreen", [0x39a77b, 0x175844]),
                ("Glacier", [0x398fb4, 0x123b5a]),
                ("Mulberry", [0xcc7099, 0x71304e]),
                ("Graphite", [0x9b9faa, 0x41444e]),
                ("Indigo", [0x756fcb, 0x252758]),
            ],
        ),
        (
            "Contrast",
            &[
                ("Midnight", [0x57616b, 0x0d1015]),
                ("Iris", [0xa97aaa, 0x3e2150]),
            ],
        ),
        (
            "Color blends",
            &[
                ("Wildflower", [0xcfa0eb, 0xd15888]),
                ("Deep Current", [0x515e72, 0x3441b1]),
                ("Mango Sorbet", [0xffd0c8, 0xe7a920]),
                ("Alpine Meadow", [0xbbe48d, 0x6a9cdb]),
                ("Fig & Oat", [0xe0c7ae, 0xc978a1]),
                ("Tide Pool", [0x41ae88, 0x12596b]),
                ("Cedar", [0x84934a, 0x5c392c]),
                ("Skyline", [0xf1a9c0, 0x37a9d8]),
                ("Sea Glass", [0x87e3d8, 0xa584d8]),
                ("Citrus Grove", [0xe7b91b, 0x2d7647]),
                ("Copperleaf", [0xb87b51, 0x78652d]),
                ("First Light", [0xffdfbf, 0xe981a7]),
            ],
        ),
        (
            "Summit classics",
            &[
                ("Juniper", [0x927c54, 0x255e54]),
                ("Festival", [0x70cde8, 0xd86f9e]),
                ("Dusk", [0x2d7496, 0x53523c]),
                ("Snowfield", [0xf2f9fb, 0x84d0e7]),
                ("Harbor", [0x3877bc, 0x133e6b]),
                ("Peach Bloom", [0xfad5d4, 0xe68269]),
            ],
        ),
    ];

    pub fn for_dark_mode(dark: bool) -> Palette {
        if dark { DARK } else { LIGHT }
    }

    pub(crate) fn for_workspace(dark: bool, focused: bool, progress: f32) -> Palette {
        let palette = for_dark_mode(dark);
        // Keep selected text, fill and focus ring together. On the dark theme
        // their contrast would disappear mid-transition if both colors faded.
        let (nav_active, nav_active_text, nav_active_focus) = if focused {
            (0xecedf0, 0x23252a, 0x344055)
        } else {
            (
                palette.nav_active,
                palette.nav_active_text,
                palette.nav_active_focus,
            )
        };
        let blend = |from, to| match progress {
            0. => from,
            1. => to,
            _ => u32::from(Rgba::interpolate(rgb(from), rgb(to), progress)) >> 8,
        };
        Palette {
            nav_rail: blend(palette.nav_rail, 0x23252a),
            nav_sidebar: blend(palette.nav_sidebar, 0x383a40),
            nav_hover: blend(palette.nav_hover, 0x494c53),
            nav_border: blend(palette.nav_border, 0x555861),
            nav_search: blend(palette.nav_search, 0x41444b),
            nav_active,
            nav_active_text,
            nav_active_focus,
            nav_text: blend(palette.nav_text, 0xf3f4f6),
            nav_muted: blend(palette.nav_muted, 0xcdd0d6),
            ..palette
        }
    }
}

pub mod space {
    pub const XS: f32 = 4.;
    pub const SM: f32 = 8.;
    pub const MD: f32 = 12.;
    pub const LG: f32 = 16.;
    pub const XL: f32 = 20.;
    pub const XXL: f32 = 24.;
}

pub mod dimension {
    pub(crate) const COMPACT_AVATAR: f32 = 22.;
    pub(crate) const ATTACHMENT_CARD_HEIGHT: f32 = 34.;
    pub(crate) const ATTACHMENT_CARD_WIDTH: f32 = 350.;
    pub(crate) const IMAGE_PREVIEW_WIDTH: f32 = 720.;
    pub(crate) const IMAGE_PREVIEW_HEIGHT: f32 = 460.;
    pub(crate) const IMAGE_THUMBNAIL_WIDTH: f32 = 280.;
    pub(crate) const IMAGE_THUMBNAIL_HEIGHT: f32 = 160.;
    pub(crate) const UNREAD_DIVIDER: f32 = 20.;
    pub(crate) const TIMELINE_DATE_DIVIDER: f32 = 34.;
    pub(crate) const MESSAGE_CONTINUATION_MIN: f32 = 29.;
    pub(crate) const READ_STATUS_HEIGHT: f32 = 34.;
    pub const WORKSPACE_RAIL: f32 = 64.;
    pub(crate) const FOCUS_PANEL_WIDTH: f32 = 320.;
    pub(crate) const WORKSPACE_MARK: f32 = 42.;
    pub(crate) const WORKSPACE_UNREAD_BADGE: f32 = 17.;
    pub(crate) const WORKSPACE_PICKER_WIDTH: f32 = 304.;
    pub(crate) const WORKSPACE_SEARCH_MAX_WIDTH: f32 = 560.;
    pub(crate) const WORKSPACE_TOP_BAR: f32 = 42.;
    #[cfg(target_os = "macos")]
    pub(crate) const MODAL_CHROME_DRAG_HEIGHT: f32 = 24.;
    pub(crate) const WORKSPACE_TOP_BAR_ACTION: f32 = 32.;
    pub(crate) const CONVERSATION_TAB_LABELS_WIDTH: f32 = 520.;
    pub(crate) const PREFERENCES_WIDTH: f32 = 800.;
    pub(crate) const PREFERENCES_NAV_WIDTH: f32 = 212.;
    pub(crate) const PREFERENCES_HEIGHT: f32 = 616.;
    pub(crate) const PREFERENCES_NAV_ROW: f32 = 30.;
    pub(crate) const PREFERENCES_NAV_ICON: f32 = 16.;
    pub(crate) const PREFERENCES_NAV_CHOICE_WIDTH: f32 = 200.;
    pub(crate) const PREFERENCES_NAV_PREVIEW_HEIGHT: f32 = 66.;
    pub(crate) const THEME_SWATCH: f32 = 38.;
    pub(crate) const THEME_PRESET_HEIGHT: f32 = 58.;
    pub(crate) const THEME_COLOR_POPOVER_WIDTH: f32 = 296.;
    pub(crate) const THEME_COLOR_PLANE_SIZE: f32 = 126.;
    pub(crate) const THEME_HUE_TRACK_HEIGHT: f32 = 10.;
    pub(crate) const PREFERENCES_SELECT_WIDTH: f32 = 284.;
    pub(crate) const PREFERENCES_ICON_SELECT_WIDTH: f32 = 300.;
    pub(crate) const PREFERENCES_SELECT_ICON: f32 = 18.;
    pub(crate) const WORKING_DAY_LABEL_WIDTH: f32 = 106.;
    pub(crate) const WORKING_DAYS_WIDTH: f32 = 160.;
    pub(crate) const WORKING_TIME_WIDTH: f32 = 130.;
    pub(crate) const PREFERENCES_FIELD_HEIGHT: f32 = 36.;
    pub(crate) const PREFERENCES_RADIO_SIZE: f32 = 14.;
    pub(crate) const PREFERENCES_RADIO_DOT: f32 = 8.;
    pub(crate) const PREFERENCES_COLOR_MODE_HEIGHT: f32 = 40.;
    pub(crate) const PREFERENCES_CAMERA_PREVIEW_WIDTH: f32 = 428.;
    pub(crate) const PREFERENCES_HEADER_GUTTER: f32 = 28.;
    pub(crate) const PREFERENCES_FIELD_WIDTH: f32 = 364.;
    pub(crate) const GIF_PICKER_WIDTH: f32 = 536.;
    pub(crate) const GIF_ROW_HEIGHT: f32 = 108.;
    pub(crate) const GIF_GRID_HEIGHT: f32 = 300.;
    pub const RAIL_ICON: f32 = 20.;
    pub(crate) const RAIL_DESTINATION_MARK: f32 = 34.;
    pub const SIDEBAR: f32 = 248.;
    pub const HEADER: f32 = 52.;
    pub(crate) const CONVERSATION_TABS: f32 = 36.;
    pub(crate) const TAB_INDICATOR: f32 = 2.;
    pub(crate) const CONVERSATION_DETAILS_MAX_WIDTH: f32 = 640.;
    pub const HEADER_ACTION: f32 = 32.;
    pub const COMPOSER_MIN: f32 = 104.;
    pub(crate) const COMPOSER_TOOL: f32 = 26.;
    pub(crate) const COMPOSER_TOOL_ICON: f32 = 15.;
    pub(crate) const EMOJI_CHOICE: f32 = 40.;
    pub(crate) const MENTION_PICKER_WIDTH: f32 = 288.;
    pub(crate) const MENTION_PICKER_LIST_HEIGHT: f32 = 224.;
    pub(crate) const MENTION_PICKER_ROW_HEIGHT: f32 = 44.;
    pub const AVATAR: f32 = 34.;
    pub(crate) const PROFILE_AVATAR: f32 = 64.;
    pub const CONVERSATION_ROW: f32 = 28.;
    pub const CONVERSATION_ROW_NARROW: f32 = 36.;
    pub(crate) const CONVERSATION_SEARCH_ROW: f32 = 44.;

    pub fn space_indent(depth: usize) -> f32 {
        // Keep room names readable even when joined Spaces are deeply nested.
        depth.min(5) as f32 * super::space::MD
    }
    pub const MESSAGE_ROW_MIN: f32 = 60.;
    pub const HISTORY_CONTROL_ROW: f32 = 38.;
    pub const MESSAGE_ACTION: f32 = 36.;
    pub(crate) const MESSAGE_ACTION_COMPACT: f32 = 28.;
    pub(crate) const MESSAGE_ACTION_NARROW_RESERVE: f32 = 3. * MESSAGE_ACTION + super::space::MD;
    pub const MESSAGE_REPLY_CONTEXT: f32 = 36.;
    pub const MESSAGE_READ_RECEIPT: f32 = 16.;
    pub const INVITATION_LIST_MAX: f32 = 176.;
    pub const MESSAGE_LINE: f32 = 21.;
    pub const MESSAGE_CODE_HEADER: f32 = 32.;
    pub const MESSAGE_CODE_FRAME: f32 = MESSAGE_CODE_HEADER + super::space::SM + 2.;
    pub const MESSAGE_BLOCK_GAP: f32 = 8.;
    // TextView sizes list markers and spacing relative to the body font.
    pub(crate) const MESSAGE_LIST_INDENT: f32 = super::typography::BODY * 1.4;
    pub(crate) const MESSAGE_LIST_ITEM_GAP: f32 = super::typography::BODY * 0.25;
    pub const MESSAGE_ACCESSORIES: f32 = 30.;
}

pub mod typography {
    pub const SECTION: f32 = 11.;
    pub const META: f32 = 12.;
    pub const BODY: f32 = 15.;
    pub(crate) const EMOJI_PREVIEW: f32 = 22.;
    pub const TITLE: f32 = 18.;
}

pub mod radius {
    pub const SM: f32 = 6.;
    pub const MD: f32 = 10.;
    pub const LG: f32 = 14.;
}

pub mod breakpoint {
    pub const NARROW: f32 = 760.;
    pub const WIDE: f32 = 960.;
    pub(crate) const THEME_GRID: f32 = 520.;
}

#[cfg(test)]
mod tests {
    use super::color;

    #[test]
    fn light_and_dark_palettes_share_semantics_without_sharing_surfaces() {
        assert_eq!(color::for_dark_mode(false), color::LIGHT);
        assert_eq!(color::for_dark_mode(true), color::DARK);
        assert_ne!(color::LIGHT.surface, color::DARK.surface);
        assert_ne!(color::LIGHT.text, color::DARK.text);
        assert_ne!(color::LIGHT.border, color::DARK.border);
    }

    #[test]
    fn rail_text_badges_and_channel_focus_keep_contrast_in_both_modes() {
        for palette in [color::LIGHT, color::DARK] {
            assert!(contrast(palette.nav_sidebar, palette.nav_text) >= 4.5);
            assert!(contrast(palette.nav_sidebar, palette.nav_muted) >= 4.5);
            assert!(contrast(palette.nav_rail, palette.nav_text) >= 4.5);
            assert!(contrast(palette.nav_rail, palette.nav_muted) >= 4.5);
            assert!(contrast(palette.nav_hover, palette.nav_text) >= 4.5);
            assert!(contrast(palette.nav_search, palette.nav_text) >= 4.5);
            assert!(contrast(palette.tab_indicator, palette.surface) >= 3.);
            assert!(contrast(palette.tab_indicator, palette.surface_hover) >= 3.);
            assert!(contrast(palette.nav_hover, palette.nav_muted) >= 4.5);
            assert!(contrast(palette.danger, palette.danger_soft) >= 4.5);
            assert!(contrast(palette.text, palette.surface_subtle) >= 4.5);
            assert!(contrast(palette.text_muted, palette.surface_subtle) >= 4.5);
            assert!(contrast(palette.focus, palette.nav_sidebar) >= 3.);
            assert!(contrast(palette.focus, palette.nav_rail) >= 3.);
            assert!(contrast(palette.nav_active_focus, palette.nav_active) >= 3.);
            assert!(contrast(palette.nav_active, palette.nav_hover) >= 3.);
            assert!(contrast(palette.nav_active_text, palette.nav_active) >= 4.5);
        }
    }

    #[test]
    fn focus_blends_navigation_without_changing_the_reading_surface() {
        for dark in [false, true] {
            let normal = color::for_workspace(dark, false, 0.);
            let focused = color::for_workspace(dark, true, 1.);
            assert_eq!(normal, color::for_dark_mode(dark));

            for step in 0..=10 {
                for active in [false, true] {
                    let progress = step as f32 / 10.;
                    let colors = color::for_workspace(dark, active, progress);
                    assert_eq!(colors.surface, normal.surface);
                    assert_eq!(colors.text, normal.text);
                    assert!(contrast(colors.nav_text, colors.nav_rail) >= 4.5);
                    assert!(contrast(colors.nav_muted, colors.nav_sidebar) >= 4.5);
                    assert!(contrast(colors.nav_active_text, colors.nav_active) >= 4.5);
                    assert!(contrast(colors.nav_active_focus, colors.nav_active) >= 3.);
                }
            }

            let halfway = color::for_workspace(dark, true, 0.5);
            assert_ne!(halfway.nav_rail, normal.nav_rail);
            assert_ne!(halfway.nav_rail, focused.nav_rail);
            assert_ne!(halfway.nav_sidebar, normal.nav_sidebar);
            assert_ne!(halfway.nav_sidebar, focused.nav_sidebar);
            assert_ne!(halfway.nav_search, normal.nav_search);
            assert_ne!(halfway.nav_search, focused.nav_search);
        }
    }

    fn contrast(foreground: u32, background: u32) -> f64 {
        fn luminance(color: u32) -> f64 {
            [(16, 0.2126), (8, 0.7152), (0, 0.0722)]
                .into_iter()
                .map(|(shift, weight)| {
                    let channel = f64::from((color >> shift) & 0xff) / 255.;
                    let linear = if channel <= 0.04045 {
                        channel / 12.92
                    } else {
                        ((channel + 0.055) / 1.055).powf(2.4)
                    };
                    weight * linear
                })
                .sum()
        }

        let a = luminance(foreground);
        let b = luminance(background);
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}
