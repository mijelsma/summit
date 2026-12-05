use gpui_kit::assets::IconName;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Availability,
    Notifications,
    Navigation,
    Home,
    Appearance,
    MessagesAndMedia,
    LanguageAndRegion,
    Accessibility,
    MarkAsRead,
    AudioAndVideo,
    Salesforce,
    ConnectedAccounts,
    PrivacyAndVisibility,
    Advanced,
}

impl Category {
    pub(super) const ALL: [Self; 14] = [
        Self::Availability,
        Self::Notifications,
        Self::Navigation,
        Self::Home,
        Self::Appearance,
        Self::MessagesAndMedia,
        Self::LanguageAndRegion,
        Self::Accessibility,
        Self::MarkAsRead,
        Self::AudioAndVideo,
        Self::Salesforce,
        Self::ConnectedAccounts,
        Self::PrivacyAndVisibility,
        Self::Advanced,
    ];

    pub(super) fn details(self) -> (&'static str, &'static str, IconName) {
        match self {
            Self::Availability => (
                "preferences-category-availability",
                "Availability",
                IconName::Clock,
            ),
            Self::Notifications => (
                "preferences-category-notifications",
                "Notifications",
                IconName::Bell,
            ),
            Self::Navigation => (
                "preferences-category-navigation",
                "Navigation",
                IconName::PanelsTopLeft,
            ),
            Self::Home => ("preferences-category-home", "Home", IconName::House),
            Self::Appearance => (
                "preferences-category-appearance",
                "Appearance",
                IconName::Paintbrush,
            ),
            Self::MessagesAndMedia => (
                "preferences-category-messages-and-media",
                "Messages & media",
                IconName::MessagesSquare,
            ),
            Self::LanguageAndRegion => (
                "preferences-category-language-and-region",
                "Language & region",
                IconName::Languages,
            ),
            Self::Accessibility => (
                "preferences-category-accessibility",
                "Accessibility",
                IconName::Accessibility,
            ),
            Self::MarkAsRead => (
                "preferences-category-mark-as-read",
                "Mark as read",
                IconName::CircleCheck,
            ),
            Self::AudioAndVideo => (
                "preferences-category-audio-and-video",
                "Audio and video",
                IconName::Video,
            ),
            Self::Salesforce => (
                "preferences-category-salesforce",
                "Salesforce",
                IconName::Cloud,
            ),
            Self::ConnectedAccounts => (
                "preferences-category-connected-accounts",
                "Connected accounts",
                IconName::Plug,
            ),
            Self::PrivacyAndVisibility => (
                "preferences-category-privacy-and-visibility",
                "Privacy and visibility",
                IconName::Lock,
            ),
            Self::Advanced => (
                "preferences-category-advanced",
                "Advanced",
                IconName::Settings,
            ),
        }
    }
}
