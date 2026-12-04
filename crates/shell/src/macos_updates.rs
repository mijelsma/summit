use std::cell::RefCell;

use gpui_kit::{App, KeyBinding, Menu, MenuItem, actions};
use gpui_updater_core::{DriverEvent, DriverEvents, UpdateDriver as _};
use gpui_updater_sparkle::{SparkleDriver, SparkleOptions};
use matrix_workspace_client::OpenPreferences;

actions!(macos_application, [CheckForUpdates, Quit]);

pub(crate) fn configure_menu(cx: &mut App) {
    let mut items = vec![
        MenuItem::action("Preferences…", OpenPreferences),
        MenuItem::separator(),
    ];
    match SparkleDriver::load(SparkleOptions::new()) {
        Ok(Some(mut updater)) => {
            updater.start(DriverEvents::new(|event| {
                if matches!(event, DriverEvent::Failed(_)) {
                    eprintln!("macOS update check or installation failed");
                }
            }));
            let updater = RefCell::new(updater);
            cx.on_action(move |_: &CheckForUpdates, _| {
                let mut updater = updater.borrow_mut();
                if updater.can_check_for_updates() {
                    updater.check();
                }
            });
            items.push(MenuItem::action("Check for Updates…", CheckForUpdates));
            items.push(MenuItem::separator());
        }
        Ok(None) => {}
        Err(_) => eprintln!("macOS update configuration could not be loaded"),
    }
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    items.push(MenuItem::action("Quit Summit", Quit));
    cx.set_menus([Menu::new("Summit").items(items)]);
}
