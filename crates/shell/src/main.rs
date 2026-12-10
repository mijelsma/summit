#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(target_family = "wasm")]
mod browser_call_devices;
#[cfg(target_family = "wasm")]
mod browser_message_alerts;
#[cfg(target_family = "wasm")]
mod browser_notification_audio;
#[cfg(target_family = "wasm")]
mod browser_reduced_motion;
#[cfg(target_family = "wasm")]
mod browser_storage;
#[cfg(target_family = "wasm")]
mod browser_updates;
#[cfg(target_os = "macos")]
mod macos_message_alerts;
#[cfg(target_os = "macos")]
mod macos_notification_dock;
#[cfg(target_os = "macos")]
mod macos_updates;
#[cfg(any(test, target_family = "wasm", target_os = "macos"))]
mod message_alert_preferences;
#[cfg(not(target_family = "wasm"))]
mod native_call_devices;
#[cfg(not(target_family = "wasm"))]
mod native_preference_file;
#[cfg(not(target_family = "wasm"))]
mod native_runtime;
#[cfg(any(target_family = "wasm", target_os = "macos"))]
mod notification_sound_assets;
#[cfg(any(test, target_family = "wasm", target_os = "macos"))]
mod pending_notification_pauses;
mod workspace_assets;
#[cfg_attr(target_family = "wasm", path = "browser_workspace_preferences.rs")]
#[cfg_attr(not(target_family = "wasm"), path = "native_workspace_preferences.rs")]
mod workspace_preferences;

#[cfg(target_family = "wasm")]
use std::borrow::Cow;
use std::rc::Rc;

use gpui_kit::{AnyWindowHandle, App, AppContext as _, Entity, KeyBinding, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_kit::{Bounds, Point, WindowBounds, px, size};
#[cfg(not(target_family = "wasm"))]
use matrix_workspace_client::ComponentGallery;
use matrix_workspace_client::{
    AccountSessionServices, OpenPreferences, WorkspacePresentation, WorkspaceScreen,
};
use matrix_workspace_core::WorkspaceSnapshot;
use matrix_workspace_matrix::{MatrixAccountSession, MatrixHomeserverDiscovery};

use crate::workspace_assets::WorkspaceAssets;
use crate::workspace_preferences::WorkspacePreferencesStore;

#[cfg(target_family = "wasm")]
const NOTO_SANS_CJK_REGULAR: &[u8] = include_bytes!("../assets/fonts/NotoSansCJK-Regular.ttc");
#[cfg(target_family = "wasm")]
const _: () = assert!(
    NOTO_SANS_CJK_REGULAR.len() == 19_484_784
        && NOTO_SANS_CJK_REGULAR[0] == b't'
        && NOTO_SANS_CJK_REGULAR[1] == b't'
        && NOTO_SANS_CJK_REGULAR[2] == b'c'
        && NOTO_SANS_CJK_REGULAR[3] == b'f'
);

#[cfg(not(target_family = "wasm"))]
fn main() -> std::io::Result<()> {
    let launch = LaunchOptions::from_args(std::env::args().skip(1));
    native_runtime::run_with_io(|| run(launch))
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_kit::platform::web_init();
    run(LaunchOptions::from_browser());
}

fn run(launch: LaunchOptions) {
    gpui_kit::application()
        .with_assets(WorkspaceAssets)
        .run(move |cx| {
            #[cfg(target_family = "wasm")]
            load_web_fonts(cx);
            gpui_kit::init(cx);
            #[cfg(target_family = "wasm")]
            browser_reduced_motion::connect(cx);
            cx.bind_keys([KeyBinding::new(
                if cfg!(target_os = "macos") {
                    "cmd-,"
                } else {
                    "ctrl-,"
                },
                OpenPreferences,
                None,
            )]);
            #[cfg(target_os = "macos")]
            macos_updates::configure_menu(cx);
            #[cfg(target_family = "wasm")]
            gpui_kit::component::Theme::update(cx, |theme| {
                theme.font_family = "Ubuntu".into();
                theme.mono_font_family = "Hack".into();
            });
            let window_options = launch.window_options();
            match launch.mode {
                #[cfg(not(target_family = "wasm"))]
                RunMode::Gallery => {
                    gpui_kit::open_window(window_options, cx, |window, cx| {
                        cx.new(|cx| ComponentGallery::new(window, cx))
                    })
                    .expect("failed to open the component gallery");
                }
                RunMode::Preview => {
                    let appearance_store = Rc::new(WorkspacePreferencesStore::new(cx));
                    let call_devices = call_device_backend(cx);
                    let workspace = gpui_kit::open_window(window_options, cx, |window, cx| {
                        cx.new(|cx| {
                            WorkspaceScreen::preview(appearance_store.clone(), window, cx)
                                .with_call_devices(call_devices, appearance_store, cx)
                        })
                    })
                    .expect("failed to open the workspace preview");
                    connect_preferences_menu(workspace, cx);
                }
                RunMode::Workspace => {
                    let account_session = Rc::new(MatrixAccountSession::default());
                    let sso_authenticator =
                        Some(account_session.clone()
                            as Rc<dyn matrix_workspace_core::SsoAuthenticator>);
                    let appearance_store = Rc::new(WorkspacePreferencesStore::new(cx));
                    let call_devices = call_device_backend(cx);
                    let workspace = WorkspaceSnapshot::new("Matrix Workspace", Vec::new(), None)
                        .expect("an empty workspace is valid");
                    let opened = gpui_kit::open_window(window_options, cx, |window, cx| {
                        cx.new(|cx| {
                            let services = AccountSessionServices::new(
                                account_session.clone(),
                                account_session.clone(),
                                account_session.clone(),
                                account_session.clone(),
                                Some(account_session.clone()),
                                sso_authenticator,
                            )
                            .with_encryption_recovery(account_session.clone())
                            .with_profile(account_session.clone())
                            .with_presence(account_session.clone())
                            .with_member_avatars(account_session.clone())
                            .with_room_notification_rules(account_session.clone())
                            .with_devices(account_session.clone())
                            .with_device_verifier(account_session.clone())
                            .with_draft_store(account_session.clone())
                            .with_bookmark_store(account_session.clone())
                            .with_account_directory(account_session);
                            #[cfg(target_family = "wasm")]
                            let services = services.with_message_alerts(Rc::new(
                                browser_message_alerts::BrowserMessageAlerts::default(),
                            ));
                            #[cfg(target_os = "macos")]
                            let services = services.with_message_alerts(Rc::new(
                                macos_message_alerts::MacMessageAlerts::new(cx),
                            ));
                            WorkspaceScreen::new(
                                WorkspacePresentation::new(workspace),
                                Rc::new(MatrixHomeserverDiscovery),
                                services,
                                appearance_store.clone(),
                                window,
                                cx,
                            )
                            .with_navigation_preferences(appearance_store.clone(), cx)
                            .with_typing_indicator_preferences(appearance_store.clone(), cx)
                            .with_home_unread_dot_preferences(appearance_store.clone(), cx)
                            .with_call_devices(call_devices, appearance_store, cx)
                            .with_gif_integration(
                                Rc::new(matrix_workspace_matrix::GiphyIntegration::default()),
                                window,
                                cx,
                            )
                        })
                    })
                    .expect("failed to open the workspace");
                    #[cfg(target_family = "wasm")]
                    browser_updates::connect(&opened.1, cx);
                    connect_preferences_menu(opened, cx);
                }
            }
            cx.activate(true);
        });
}

#[cfg(target_family = "wasm")]
fn call_device_backend(_: &App) -> Rc<dyn matrix_workspace_core::CallDeviceBackend> {
    Rc::new(browser_call_devices::BrowserCallDevices)
}

#[cfg(not(target_family = "wasm"))]
fn call_device_backend(cx: &App) -> Rc<dyn matrix_workspace_core::CallDeviceBackend> {
    Rc::new(native_call_devices::NativeCallDevices::new(
        cx.background_executor().clone(),
    ))
}

fn connect_preferences_menu(
    (window, screen): (AnyWindowHandle, Entity<WorkspaceScreen>),
    cx: &mut App,
) {
    // The native menu also needs a dispatch target before any control has focus.
    let screen = screen.downgrade();
    cx.on_action(move |_: &OpenPreferences, cx| {
        let screen = screen.clone();
        // The window can still be borrowed by the menu or key dispatch.
        cx.defer(move |cx| {
            if cx
                .active_window()
                .is_some_and(|active| active.window_id() == window.window_id())
            {
                let _ = window.update(cx, |_, window, cx| {
                    let _ = screen.update(cx, |screen, cx| screen.open_preferences(window, cx));
                });
            }
        });
    });
}

#[cfg(target_family = "wasm")]
fn load_web_fonts(cx: &gpui_kit::App) {
    cx.text_system()
        .add_fonts(web_fonts())
        .expect("failed to load browser fonts");
}

#[cfg(target_family = "wasm")]
fn web_fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        Cow::Borrowed(epaint_default_fonts::UBUNTU_LIGHT),
        Cow::Borrowed(epaint_default_fonts::HACK_REGULAR),
        Cow::Borrowed(NOTO_SANS_CJK_REGULAR),
    ]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RunMode {
    Workspace,
    Preview,
    #[cfg(not(target_family = "wasm"))]
    Gallery,
}

struct LaunchOptions {
    mode: RunMode,
    #[cfg(not(target_family = "wasm"))]
    narrow: bool,
}

impl LaunchOptions {
    #[cfg(not(target_family = "wasm"))]
    fn from_args(arguments: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let mut mode = RunMode::Workspace;
        let mut narrow = false;
        for argument in arguments {
            match argument.as_ref() {
                "--gallery" => mode = RunMode::Gallery,
                "--preview" if mode == RunMode::Workspace => mode = RunMode::Preview,
                "--narrow" => narrow = true,
                _ => {}
            }
        }
        Self { mode, narrow }
    }

    #[cfg(target_family = "wasm")]
    fn from_browser() -> Self {
        let preview = web_sys::window()
            .and_then(|window| window.location().search().ok())
            .and_then(|query| web_sys::UrlSearchParams::new_with_str(&query).ok())
            .is_some_and(|parameters| {
                parameters.get("preview").as_deref() == Some("1")
                    && !parameters.has("loginToken")
                    && !parameters.has("matrix_sso")
            });
        let mode = if preview {
            RunMode::Preview
        } else {
            RunMode::Workspace
        };
        Self { mode }
    }

    fn window_options(&self) -> WindowOptions {
        #[cfg(target_family = "wasm")]
        {
            let _ = self;
            WindowOptions::default()
        }

        #[cfg(not(target_family = "wasm"))]
        {
            self.native_window_options()
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn native_window_options(&self) -> WindowOptions {
        let viewport = match (self.mode, self.narrow) {
            (RunMode::Gallery, false) => size(px(1040.), px(940.)),
            (RunMode::Gallery, true) => size(px(620.), px(1000.)),
            (_, false) => size(px(1180.), px(800.)),
            (_, true) => size(px(620.), px(780.)),
        };

        #[cfg(target_os = "macos")]
        let mut options = if self.mode != RunMode::Gallery {
            gpui_kit::component::TitleBar::window_options()
        } else {
            WindowOptions::default()
        };
        #[cfg(not(target_os = "macos"))]
        let mut options = WindowOptions::default();
        if let Some(titlebar) = &mut options.titlebar {
            titlebar.title = Some("Summit".into());
        }

        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: viewport,
            })),
            ..options
        }
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::{LaunchOptions, RunMode};

    #[test]
    fn starts_the_matrix_workspace_unless_preview_is_explicit() {
        assert_eq!(
            LaunchOptions::from_args(["--narrow"]).mode,
            RunMode::Workspace
        );
        let preview = LaunchOptions::from_args(["--preview", "--narrow"]);
        assert_eq!(preview.mode, RunMode::Preview);
        assert!(preview.narrow);
        assert_eq!(
            LaunchOptions::from_args(["--preview", "--gallery"]).mode,
            RunMode::Gallery
        );
    }
}
